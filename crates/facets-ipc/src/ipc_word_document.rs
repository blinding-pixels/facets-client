use crate::{ExportDocumentBlockDto, ExportDocumentBlockKindDto, ExportDocumentRunDto};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::Write as _;
use zeroize::Zeroizing;

const EMU_PER_PIXEL: u64 = 9_525;
const MAX_IMAGE_WIDTH_EMU: u64 = 5_486_400;
const INDENT_STEP: u32 = 720;
const HANGING_INDENT: u32 = 360;
const BULLETS: [&str; 3] = ["\u{2022}", "\u{25E6}", "\u{25AA}"];

pub(crate) struct WordImage {
    bytes: Zeroizing<Vec<u8>>,
    extension: &'static str,
    width: u32,
    height: u32,
}

impl WordImage {
    pub(crate) fn read(bytes: Zeroizing<Vec<u8>>) -> image::ImageResult<Self> {
        let format = image::guess_format(&bytes)?;
        let extension = match format {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpeg",
            image::ImageFormat::Gif => "gif",
            image::ImageFormat::WebP => {
                let decoded = image::load_from_memory_with_format(&bytes, format)?;
                let mut png = Zeroizing::new(Vec::new());
                decoded.write_to(
                    &mut std::io::Cursor::new(&mut *png),
                    image::ImageFormat::Png,
                )?;
                return Ok(Self {
                    width: decoded.width(),
                    height: decoded.height(),
                    bytes: png,
                    extension: "png",
                });
            }
            unsupported => {
                let hint = image::error::ImageFormatHint::Exact(unsupported);
                return Err(image::ImageError::Unsupported(
                    image::error::UnsupportedError::from_format_and_kind(
                        hint.clone(),
                        image::error::UnsupportedErrorKind::Format(hint),
                    ),
                ));
            }
        };
        let (width, height) =
            image::ImageReader::with_format(std::io::Cursor::new(&*bytes), format)
                .into_dimensions()?;
        Ok(Self {
            bytes,
            extension,
            width,
            height,
        })
    }

    fn extent(&self) -> (u64, u64) {
        let width = u64::from(self.width.max(1)) * EMU_PER_PIXEL;
        let height = u64::from(self.height.max(1)) * EMU_PER_PIXEL;
        if width <= MAX_IMAGE_WIDTH_EMU {
            (width, height)
        } else {
            (MAX_IMAGE_WIDTH_EMU, height * MAX_IMAGE_WIDTH_EMU / width)
        }
    }
}

#[derive(Default)]
struct Relationships {
    entries: Vec<(String, &'static str, String, bool)>,
}

impl Relationships {
    fn add(&mut self, kind: &'static str, target: String, external: bool) -> String {
        let id = format!("rId{}", self.entries.len() + 1);
        self.entries.push((id.clone(), kind, target, external));
        id
    }

    fn xml(&self) -> String {
        let mut xml = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        );
        for (id, kind, target, external) in &self.entries {
            let _ = write!(
                xml,
                r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{}"{}/>"#,
                escape(target),
                if *external {
                    r#" TargetMode="External""#
                } else {
                    ""
                }
            );
        }
        xml.push_str("</Relationships>");
        xml
    }
}

struct Body<'a> {
    images: &'a HashMap<String, WordImage>,
    relationships: Relationships,
    media: Vec<(String, &'a WordImage)>,
    embedded: HashMap<&'a str, String>,
    lists: BTreeMap<u32, (bool, u32, u8)>,
    pictures: usize,
    xml: Zeroizing<String>,
}

pub(crate) fn word_document(
    blocks: &[ExportDocumentBlockDto],
    images: &HashMap<String, WordImage>,
) -> zip::result::ZipResult<Zeroizing<Vec<u8>>> {
    let mut body = Body {
        images,
        relationships: Relationships::default(),
        media: Vec::new(),
        embedded: HashMap::new(),
        lists: BTreeMap::new(),
        pictures: 0,
        xml: Zeroizing::new(String::new()),
    };
    body.relationships.add("styles", "styles.xml".into(), false);
    body.relationships
        .add("numbering", "numbering.xml".into(), false);
    for block in blocks {
        body.paragraph(block);
    }
    let mut document = Zeroizing::new(String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>"#,
    ));
    if body.xml.is_empty() {
        document.push_str("<w:p/>");
    }
    document.push_str(&body.xml);
    document.push_str("</w:body></w:document>");

    let mut packaged = Zeroizing::new(Vec::new());
    let mut archive = zip::ZipWriter::new(std::io::Cursor::new(&mut *packaged));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut part = |name: &str, bytes: &[u8]| -> zip::result::ZipResult<()> {
        archive.start_file(name, options)?;
        archive.write_all(bytes)?;
        Ok(())
    };
    part("[Content_Types].xml", CONTENT_TYPES.as_bytes())?;
    part("_rels/.rels", PACKAGE_RELATIONSHIPS.as_bytes())?;
    part(
        "word/_rels/document.xml.rels",
        body.relationships.xml().as_bytes(),
    )?;
    part("word/document.xml", document.as_bytes())?;
    part("word/styles.xml", STYLES.as_bytes())?;
    part("word/numbering.xml", numbering(&body.lists).as_bytes())?;
    for (name, image) in &body.media {
        part(&format!("word/{name}"), &image.bytes)?;
    }
    archive.finish()?;
    Ok(packaged)
}

impl<'a> Body<'a> {
    fn paragraph(&mut self, block: &'a ExportDocumentBlockDto) {
        let mut properties = String::new();
        match &block.kind {
            ExportDocumentBlockKindDto::Heading { level } => {
                let _ = write!(
                    properties,
                    r#"<w:pStyle w:val="Heading{}"/>"#,
                    (*level).clamp(1, 6)
                );
            }
            ExportDocumentBlockKindDto::Code => properties.push_str(r#"<w:pStyle w:val="Code"/>"#),
            ExportDocumentBlockKindDto::Paragraph | ExportDocumentBlockKindDto::File { .. } => {
                if block.quote_depth > 0 {
                    properties.push_str(r#"<w:pStyle w:val="Quote"/>"#);
                }
            }
        }
        let missing_image = matches!(&block.kind, ExportDocumentBlockKindDto::File { file_id, image: true, .. } if !self.images.contains_key(file_id));
        if missing_image {
            properties.push_str(r#"<w:pBdr><w:top w:val="single" w:sz="4" w:space="4" w:color="999999"/><w:left w:val="single" w:sz="4" w:space="4" w:color="999999"/><w:bottom w:val="single" w:sz="4" w:space="4" w:color="999999"/><w:right w:val="single" w:sz="4" w:space="4" w:color="999999"/></w:pBdr>"#);
        }
        let quote_indent = u32::from(block.quote_depth) * INDENT_STEP;
        match block.list {
            Some(place) => {
                let level = place.level.min(8);
                self.lists
                    .entry(place.list)
                    .or_insert((place.ordered, place.start.max(1), level));
                if place.marker {
                    let _ = write!(
                        properties,
                        r#"<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{}"/></w:numPr>"#,
                        place.list + 1
                    );
                }
                let _ = write!(
                    properties,
                    r#"<w:ind w:left="{}" w:hanging="{}"/>"#,
                    quote_indent + (u32::from(level) + 1) * INDENT_STEP,
                    if place.marker { HANGING_INDENT } else { 0 }
                );
            }
            None if quote_indent > 0 => {
                let _ = write!(properties, r#"<w:ind w:left="{quote_indent}"/>"#);
            }
            None => {}
        }
        self.xml.push_str("<w:p>");
        if !properties.is_empty() {
            let _ = write!(self.xml, "<w:pPr>{properties}</w:pPr>");
        }
        match &block.kind {
            ExportDocumentBlockKindDto::File { file_id, label, .. } => {
                match images_of(self).get(file_id) {
                    Some(image) => self.image(file_id, label, image),
                    None => self.text_run(label, r#"<w:i/>"#),
                }
            }
            ExportDocumentBlockKindDto::Code => {
                for run in &block.runs {
                    self.text_run(&run.text, r#"<w:rStyle w:val="CodeChar"/>"#);
                }
            }
            ExportDocumentBlockKindDto::Paragraph | ExportDocumentBlockKindDto::Heading { .. } => {
                for run in &block.runs {
                    self.run(run);
                }
            }
        }
        self.xml.push_str("</w:p>");
    }

    fn run(&mut self, run: &ExportDocumentRunDto) {
        let mut properties = String::new();
        if run.code {
            properties.push_str(r#"<w:rStyle w:val="CodeChar"/>"#);
        }
        let link = run.link.as_deref().filter(|href| {
            ["https:", "http:", "mailto:"].iter().any(|scheme| {
                href.get(..scheme.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
            })
        });
        if link.is_some() && !run.code {
            properties.push_str(r#"<w:rStyle w:val="Hyperlink"/>"#);
        }
        if run.bold {
            properties.push_str("<w:b/>");
        }
        if run.italic {
            properties.push_str("<w:i/>");
        }
        match link {
            Some(href) => {
                let id = self.relationships.add("hyperlink", href.to_string(), true);
                let _ = write!(self.xml, r#"<w:hyperlink r:id="{id}">"#);
                self.text_run(&run.text, &properties);
                self.xml.push_str("</w:hyperlink>");
            }
            None => self.text_run(&run.text, &properties),
        }
    }

    fn text_run(&mut self, text: &str, properties: &str) {
        self.xml.push_str("<w:r>");
        if !properties.is_empty() {
            let _ = write!(self.xml, "<w:rPr>{properties}</w:rPr>");
        }
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                self.xml.push_str("<w:br/>");
            }
            for (index, piece) in line.split('\t').enumerate() {
                if index > 0 {
                    self.xml.push_str("<w:tab/>");
                }
                if !piece.is_empty() {
                    let _ = write!(
                        self.xml,
                        r#"<w:t xml:space="preserve">{}</w:t>"#,
                        escape(piece)
                    );
                }
            }
        }
        self.xml.push_str("</w:r>");
    }

    fn image(&mut self, file_id: &'a str, label: &str, image: &'a WordImage) {
        let id = match self.embedded.get(file_id) {
            Some(id) => id.clone(),
            None => {
                let name = format!("media/image{}.{}", self.media.len() + 1, image.extension);
                let id = self.relationships.add("image", name.clone(), false);
                self.media.push((name, image));
                self.embedded.insert(file_id, id.clone());
                id
            }
        };
        self.pictures += 1;
        let picture = self.pictures;
        let (width, height) = image.extent();
        let label = escape(label);
        let _ = write!(
            self.xml,
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{width}" cy="{height}"/><wp:docPr id="{picture}" name="Picture {picture}" descr="{label}"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="{picture}" name="Picture {picture}" descr="{label}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{id}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{width}" cy="{height}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        );
    }
}

fn images_of<'a>(body: &Body<'a>) -> &'a HashMap<String, WordImage> {
    body.images
}

fn numbering(lists: &BTreeMap<u32, (bool, u32, u8)>) -> String {
    let mut xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    for (abstract_id, ordered) in [(0, false), (1, true)] {
        let _ = write!(
            xml,
            r#"<w:abstractNum w:abstractNumId="{abstract_id}"><w:multiLevelType w:val="hybridMultilevel"/>"#
        );
        for (level, bullet) in (0..9u32).zip(BULLETS.iter().cycle()) {
            let (format, text) = if ordered {
                ("decimal", format!("%{}.", level + 1))
            } else {
                ("bullet", (*bullet).to_string())
            };
            let _ = write!(
                xml,
                r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{format}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{}" w:hanging="{HANGING_INDENT}"/></w:pPr></w:lvl>"#,
                (level + 1) * INDENT_STEP
            );
        }
        xml.push_str("</w:abstractNum>");
    }
    for (list, (ordered, start, level)) in lists {
        let _ = write!(
            xml,
            r#"<w:num w:numId="{}"><w:abstractNumId w:val="{}"/><w:lvlOverride w:ilvl="{level}"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#,
            list + 1,
            u8::from(*ordered)
        );
    }
    xml.push_str("</w:numbering>");
    xml
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '\t' | '\n' | '\r' => escaped.push(character),
            character if character.is_control() || matches!(character, '\u{FFFE}' | '\u{FFFF}') => {
            }
            character => escaped.push(character),
        }
    }
    escaped
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Default Extension="gif" ContentType="image/gif"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/></Types>"#;

const PACKAGE_RELATIONSHIPS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Calibri" w:hAnsi="Calibri" w:eastAsia="Calibri" w:cs="Calibri"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="160" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="360" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="36"/><w:szCs w:val="36"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading2"><w:name w:val="heading 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="320" w:after="120"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:b/><w:sz w:val="30"/><w:szCs w:val="30"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading3"><w:name w:val="heading 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="280" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:b/><w:sz w:val="26"/><w:szCs w:val="26"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading4"><w:name w:val="heading 4"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="3"/></w:pPr><w:rPr><w:b/><w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading5"><w:name w:val="heading 5"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="4"/></w:pPr><w:rPr><w:b/><w:i/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Heading6"><w:name w:val="heading 6"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="80"/><w:outlineLvl w:val="5"/></w:pPr><w:rPr><w:i/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:qFormat/><w:rPr><w:i/><w:color w:val="555555"/></w:rPr></w:style><w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:shd w:val="clear" w:color="auto" w:fill="F2F2F2"/><w:spacing w:after="160" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:rFonts w:ascii="Menlo" w:hAnsi="Menlo" w:cs="Consolas"/><w:sz w:val="19"/><w:szCs w:val="19"/></w:rPr></w:style><w:style w:type="character" w:styleId="CodeChar"><w:name w:val="Code Char"/><w:rPr><w:rFonts w:ascii="Menlo" w:hAnsi="Menlo" w:cs="Consolas"/><w:sz w:val="19"/><w:szCs w:val="19"/></w:rPr></w:style><w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style></w:styles>"#;
