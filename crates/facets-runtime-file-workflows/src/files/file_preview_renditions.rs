use std::io::{BufReader, Read, Seek};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use facets_runtime_foundation::runtime_foundation::runtime_wait_clock::{
    RuntimeWait, RuntimeWaits,
};

use facets_crypto::Zeroizing;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};

use super::preview_policy::{classify_from_signature, FilePreviewClass};
use super::tree_manifest_projection::{FileContentFactsV1, ImageFormatV1};

pub(super) const RENDITION_SOURCE_MAX_BYTES: u64 = 64 * 1024 * 1024;
pub(super) const SIGNATURE_PROBE_BYTES: usize = 8192;
const IMAGE_PREVIEW_MAX_EDGE_PIXELS: u32 = 2048;
const PDF_PREVIEW_MAX_EDGE_PIXELS: f32 = 1600.0;
const PDF_PREVIEW_DEADLINE: Duration = Duration::from_secs(2);
const IMAGE_DECODE_MAX_EDGE_PIXELS: u32 = 16_384;
const IMAGE_DECODE_MAX_ALLOC_BYTES: u64 = 512 * 1024 * 1024;
const PREVIEW_JPEG_QUALITIES: [u8; 4] = [85, 75, 60, 45];

#[derive(Default)]
struct AbandonedPdfRenders {
    running: Mutex<usize>,
    ended: Condvar,
}

impl AbandonedPdfRenders {
    fn running(&self) -> usize {
        *self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn abandoned_pdf_render_settled_at_deadline(&self, settled: &AtomicBool) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if !settled.swap(true, Ordering::AcqRel) {
            *running += 1;
        }
    }

    fn abandoned_pdf_render_settled_by_render(&self, settled: &AtomicBool) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if settled.swap(true, Ordering::AcqRel) {
            *running -= 1;
            drop(running);
            self.ended.notify_all();
        }
    }
}

#[derive(Default)]
pub(super) struct PdfPreviewRenders {
    abandoned: Arc<AbandonedPdfRenders>,
    waits: RuntimeWaits,
}

impl PdfPreviewRenders {
    pub(super) fn new(waits: RuntimeWaits) -> Self {
        Self {
            waits,
            ..Self::default()
        }
    }
}

pub(super) struct PlannedFileRenditions {
    pub(super) facts: FileContentFactsV1,
    pub(super) preview: Option<FilePreviewJpeg>,
}

pub(super) struct FilePreviewJpeg {
    pub(super) bytes: Zeroizing<Vec<u8>>,
    pub(super) pixel_width: u32,
    pub(super) pixel_height: u32,
}

pub(super) enum RenditionSourceKind {
    Image(ImageFormatV1),
    Pdf,
    Other,
}

pub(super) fn rendition_source_kind(signature_probe: &[u8]) -> RenditionSourceKind {
    let Some(kind) = infer::get(signature_probe) else {
        return RenditionSourceKind::Other;
    };
    match classify_from_signature(kind.mime_type(), kind.extension()) {
        FilePreviewClass::RasterImage => match kind.mime_type() {
            "image/jpeg" => RenditionSourceKind::Image(ImageFormatV1::Jpeg),
            "image/png" => RenditionSourceKind::Image(ImageFormatV1::Png),
            "image/webp" => RenditionSourceKind::Image(ImageFormatV1::WebP),
            "image/gif" => RenditionSourceKind::Image(ImageFormatV1::Gif),
            _ => RenditionSourceKind::Other,
        },
        FilePreviewClass::Pdf => RenditionSourceKind::Pdf,
        _ => RenditionSourceKind::Other,
    }
}

pub(super) fn plan_file_renditions<R: Read + Seek + ?Sized>(
    kind: &RenditionSourceKind,
    source: Option<&mut R>,
    source_size_bytes: u64,
    pdf_renders: &PdfPreviewRenders,
    store: &super::FilesStoreHandle,
) -> PlannedFileRenditions {
    let other = PlannedFileRenditions {
        facts: FileContentFactsV1::Other,
        preview: None,
    };
    match (kind, source) {
        (RenditionSourceKind::Image(format), Some(source)) => {
            plan_image_renditions(*format, source, store).unwrap_or(other)
        }
        (RenditionSourceKind::Pdf, Some(source)) => {
            plan_pdf_renditions(source, source_size_bytes, pdf_renders, store)
        }
        (RenditionSourceKind::Pdf, None) => PlannedFileRenditions {
            facts: FileContentFactsV1::Pdf { page_count: None },
            preview: None,
        },
        _ => other,
    }
}

struct DecodedImageSource {
    image: DynamicImage,
    full_width: u32,
    full_height: u32,
    orientation: Orientation,
}

fn plan_image_renditions<R: Read + Seek + ?Sized>(
    format: ImageFormatV1,
    source: &mut R,
    store: &super::FilesStoreHandle,
) -> Option<PlannedFileRenditions> {
    let DecodedImageSource {
        image,
        full_width: decoded_width,
        full_height: decoded_height,
        orientation,
    } = {
        let decoded = match format {
            ImageFormatV1::Jpeg => decode_jpeg_at_preview_scale(source, store),
            ImageFormatV1::Png => decode_image_source(ImageFormat::Png, source, store),
            ImageFormatV1::WebP => decode_image_source(ImageFormat::WebP, source, store),
            ImageFormatV1::Gif => decode_image_source(ImageFormat::Gif, source, store),
        };
        match decoded {
            Ok(decoded) => decoded,
            Err(error) => {
                let _ = error;
                return None;
            }
        }
    };
    if decoded_width == 0 {
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_WIDTH_EMPTY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_WIDTH_EMPTY,
        );
        return None;
    }
    if decoded_height == 0 {
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_HEIGHT_EMPTY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_HEIGHT_EMPTY,
        );
        return None;
    }
    let long_edge = decoded_width.max(decoded_height);
    let mut preview_image = if long_edge > IMAGE_PREVIEW_MAX_EDGE_PIXELS {
        let ratio = f64::from(IMAGE_PREVIEW_MAX_EDGE_PIXELS) / f64::from(long_edge);
        let preview_edge = |edge: u32| ((f64::from(edge) * ratio).round() as u32).max(1);
        image.thumbnail_exact(preview_edge(decoded_width), preview_edge(decoded_height))
    } else {
        image
    };
    preview_image.apply_orientation(orientation);
    let (pixel_width, pixel_height) = match orientation {
        Orientation::Rotate90
        | Orientation::Rotate270
        | Orientation::Rotate90FlipH
        | Orientation::Rotate270FlipH => (decoded_height, decoded_width),
        Orientation::NoTransforms
        | Orientation::Rotate180
        | Orientation::FlipHorizontal
        | Orientation::FlipVertical => (decoded_width, decoded_height),
    };
    let facts = FileContentFactsV1::Image {
        format,
        pixel_width,
        pixel_height,
    };
    let preview = encode_preview_jpeg(preview_image, store)?;
    Some(PlannedFileRenditions {
        facts,
        preview: Some(preview),
    })
}

type ImageSourceDecode = Result<DecodedImageSource, Box<dyn std::error::Error>>;

fn decode_image_source<R: Read + Seek + ?Sized>(
    format: ImageFormat,
    source: &mut R,
    store: &super::FilesStoreHandle,
) -> ImageSourceDecode {
    let mut reader = ImageReader::with_format(BufReader::new(source), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(IMAGE_DECODE_MAX_EDGE_PIXELS);
    limits.max_image_height = Some(IMAGE_DECODE_MAX_EDGE_PIXELS);
    limits.max_alloc = Some(IMAGE_DECODE_MAX_ALLOC_BYTES);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().inspect_err(|error| {
        let cause = facets_runtime_foundation::ImageFailureSite::FilesRenditionImageReaderCreate
            .class(
                crate::IoFailureSite::FilesRenditionImageReaderCreateIo,
                error,
            );
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_READER_CREATE,
            cause,
        );
    })?;
    let orientation = decoder
        .orientation()
        .inspect_err(|error| {
            let cause =
                facets_runtime_foundation::ImageFailureSite::FilesRenditionImageOrientationRead
                    .class(
                        crate::IoFailureSite::FilesRenditionImageOrientationReadIo,
                        error,
                    );
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_ORIENTATION_READ,
                cause,
            );
        })
        .unwrap_or(Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder).inspect_err(|error| {
        let cause = facets_runtime_foundation::ImageFailureSite::FilesRenditionImagePixelsDecode
            .class(
                crate::IoFailureSite::FilesRenditionImagePixelsDecodeIo,
                error,
            );
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_IMAGE_PIXELS_DECODE,
            cause,
        );
    })?;
    Ok(DecodedImageSource {
        full_width: image.width(),
        full_height: image.height(),
        image,
        orientation,
    })
}

fn decode_jpeg_at_preview_scale<R: Read + ?Sized>(
    source: &mut R,
    store: &super::FilesStoreHandle,
) -> ImageSourceDecode {
    let mut decoder = jpeg_decoder::Decoder::new(BufReader::new(source));
    decoder.read_info().inspect_err(|error| { let cause = match error { jpeg_decoder::Error::Format(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_FORMAT, jpeg_decoder::Error::Unsupported(feature) => match feature { jpeg_decoder::UnsupportedFeature::Hierarchical => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_HIERARCHICAL, jpeg_decoder::UnsupportedFeature::ArithmeticEntropyCoding => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING, jpeg_decoder::UnsupportedFeature::SamplePrecision(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_SAMPLE_PRECISION, jpeg_decoder::UnsupportedFeature::ComponentCount(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_COMPONENT_COUNT, jpeg_decoder::UnsupportedFeature::DNL => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_DNL, jpeg_decoder::UnsupportedFeature::SubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::NonIntegerSubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::ColorTransform(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_UNSUPPORTED_COLOR_TRANSFORM, }, jpeg_decoder::Error::Io(error) => crate::IoFailureSite::FilesRenditionJpegHeaderReadIo.class(error.kind()), jpeg_decoder::Error::Internal(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ_INTERNAL }; store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_READ,cause); })?;
    let info = decoder.info().ok_or_else(|| {
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_MISSING,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_HEADER_MISSING,
        );
        "jpeg_header_missing"
    })?;
    let (full_width, full_height) = (u32::from(info.width), u32::from(info.height));
    let full_decode_bytes = u64::from(full_width)
        * u64::from(full_height)
        * info.pixel_format.pixel_bytes().min(3) as u64;
    if full_width.max(full_height) > IMAGE_DECODE_MAX_EDGE_PIXELS {
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_DIMENSION_LIMIT,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_DIMENSION_LIMIT,
        );
        return Err("jpeg_over_decode_limits".into());
    }
    if full_decode_bytes > IMAGE_DECODE_MAX_ALLOC_BYTES {
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_ALLOCATION_LIMIT,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_ALLOCATION_LIMIT,
        );
        return Err("jpeg_over_decode_limits".into());
    }
    let preview_edge = IMAGE_PREVIEW_MAX_EDGE_PIXELS as u16;
    let (width, height) = decoder.scale(preview_edge, preview_edge).inspect_err(|error| { let cause = match error { jpeg_decoder::Error::Format(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_FORMAT, jpeg_decoder::Error::Unsupported(feature) => match feature { jpeg_decoder::UnsupportedFeature::Hierarchical => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_HIERARCHICAL, jpeg_decoder::UnsupportedFeature::ArithmeticEntropyCoding => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING, jpeg_decoder::UnsupportedFeature::SamplePrecision(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_SAMPLE_PRECISION, jpeg_decoder::UnsupportedFeature::ComponentCount(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_COMPONENT_COUNT, jpeg_decoder::UnsupportedFeature::DNL => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_DNL, jpeg_decoder::UnsupportedFeature::SubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::NonIntegerSubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::ColorTransform(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_UNSUPPORTED_COLOR_TRANSFORM, }, jpeg_decoder::Error::Io(error) => crate::IoFailureSite::FilesRenditionJpegScaleSelectIo.class(error.kind()), jpeg_decoder::Error::Internal(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT_INTERNAL }; store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SCALE_SELECT,cause); })?;
    let (width, height) = (u32::from(width), u32::from(height));
    let pixels = decoder.decode().inspect_err(|error| { let cause = match error { jpeg_decoder::Error::Format(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_FORMAT, jpeg_decoder::Error::Unsupported(feature) => match feature { jpeg_decoder::UnsupportedFeature::Hierarchical => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_HIERARCHICAL, jpeg_decoder::UnsupportedFeature::ArithmeticEntropyCoding => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_ARITHMETIC_ENTROPY_CODING, jpeg_decoder::UnsupportedFeature::SamplePrecision(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_SAMPLE_PRECISION, jpeg_decoder::UnsupportedFeature::ComponentCount(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_COMPONENT_COUNT, jpeg_decoder::UnsupportedFeature::DNL => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_DNL, jpeg_decoder::UnsupportedFeature::SubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::NonIntegerSubsamplingRatio => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_NON_INTEGER_SUBSAMPLING_RATIO, jpeg_decoder::UnsupportedFeature::ColorTransform(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_UNSUPPORTED_COLOR_TRANSFORM, }, jpeg_decoder::Error::Io(error) => crate::IoFailureSite::FilesRenditionJpegPixelsDecodeIo.class(error.kind()), jpeg_decoder::Error::Internal(_) => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE_INTERNAL }; store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_PIXELS_DECODE,cause); })?;
    let unsized_pixels = "jpeg_pixels_unsized";
    let image = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => DynamicImage::ImageLuma8(
            image::GrayImage::from_raw(width, height, pixels).ok_or_else(|| {
                store.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_LUMA_BUFFER_INVALID,
                    crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_LUMA_BUFFER_INVALID,
                );
                unsized_pixels
            })?,
        ),
        jpeg_decoder::PixelFormat::RGB24 => DynamicImage::ImageRgb8(
            image::RgbImage::from_raw(width, height, pixels).ok_or_else(|| {
                store.record_failure(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_RGB_BUFFER_INVALID,
                    crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_RGB_BUFFER_INVALID,
                );
                unsized_pixels
            })?,
        ),
        jpeg_decoder::PixelFormat::CMYK32 => {
            let rgb = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|cmyk| {
                    let white = 255 - u16::from(cmyk[3]);
                    [0, 1, 2].map(|ink| ((255 - u16::from(cmyk[ink])) * white / 255) as u8)
                })
                .collect();
            DynamicImage::ImageRgb8(
                image::RgbImage::from_raw(width, height, rgb).ok_or_else(|| { store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_CMYK_BUFFER_INVALID,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_CMYK_BUFFER_INVALID); unsized_pixels })?,
            )
        }
        jpeg_decoder::PixelFormat::L16 => {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SIXTEEN_BIT_UNSUPPORTED,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_SIXTEEN_BIT_UNSUPPORTED,
            );
            return Err("jpeg_sixteen_bit_unsupported".into());
        }
    };
    Ok(DecodedImageSource {
        image,
        full_width,
        full_height,
        orientation: decoder
            .exif_data()
            .and_then(Orientation::from_exif_chunk)
            .unwrap_or(Orientation::NoTransforms),
    })
}

fn plan_pdf_renditions<R: Read + Seek + ?Sized>(
    source: &mut R,
    source_size_bytes: u64,
    pdf_renders: &PdfPreviewRenders,
    store: &super::FilesStoreHandle,
) -> PlannedFileRenditions {
    let unrendered = || PlannedFileRenditions {
        facts: FileContentFactsV1::Pdf { page_count: None },
        preview: None,
    };
    if pdf_renders.abandoned.running() > 0 {
        return unrendered();
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(
        usize::try_from(source_size_bytes).unwrap_or_default(),
    ));
    if source
        .take(source_size_bytes)
        .read_to_end(&mut bytes)
        .inspect_err(|error| {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_SOURCE_READ,
                crate::IoFailureSite::FilesRenditionPdfSourceReadIo.class(error.kind()),
            );
        })
        .is_err()
    {
        return unrendered();
    }
    let source = Arc::new(bytes);
    let (sender, receiver) = mpsc::channel();
    let settled = Arc::new(AtomicBool::new(false));
    let render_settled = Arc::clone(&settled);
    let abandoned = Arc::clone(&pdf_renders.abandoned);
    let render_store = store.clone();
    let spawned = std::thread::Builder::new()
        .name("facets-pdf-preview".to_string())
        .spawn(move || {
            let _ = sender.send(render_pdf_first_page(source, &render_store)).inspect_err(|error| { let _ = error; render_store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RESULT_SEND_DISCONNECTED,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RESULT_SEND_DISCONNECTED); });
            abandoned.abandoned_pdf_render_settled_by_render(&render_settled);
        }).inspect_err(|error| { store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_THREAD_SPAWN,crate::IoFailureSite::FilesRenditionPdfThreadSpawnIo.class(error.kind())); });
    let deadline = pdf_renders.waits.deadline(PDF_PREVIEW_DEADLINE);
    let rendered = match (spawned, deadline) {
        (Ok(_), Some(deadline)) => {
            match pdf_renders
                .waits
                .recv(RuntimeWait::PdfPreviewRender, &receiver, deadline)
            {
                Ok(rendered) => rendered,
                Err(error) => {
                    match error {
                        std::sync::mpsc::RecvTimeoutError::Timeout => {
                            store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_TIMEOUT,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_TIMEOUT);
                        }
                        std::sync::mpsc::RecvTimeoutError::Disconnected => {
                            store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_DISCONNECTED,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WAIT_DISCONNECTED);
                        }
                    }
                    pdf_renders
                        .abandoned
                        .abandoned_pdf_render_settled_at_deadline(&settled);
                    None
                }
            }
        }
        (Err(error), _) => {
            let _ = error;
            None
        }
        (Ok(_), None) => {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_DEADLINE_UNAVAILABLE,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_DEADLINE_UNAVAILABLE,
            );
            None
        }
    };
    match rendered {
        Some((page_count, preview)) => PlannedFileRenditions {
            facts: FileContentFactsV1::Pdf {
                page_count: Some(page_count),
            },
            preview,
        },
        None => unrendered(),
    }
}

fn render_pdf_first_page(
    source: Arc<Zeroizing<Vec<u8>>>,
    store: &super::FilesStoreHandle,
) -> Option<(u32, Option<FilePreviewJpeg>)> {
    let pdf_result = hayro::hayro_syntax::Pdf::new(source).inspect_err(|error| { let cause = match error { hayro::hayro_syntax::LoadPdfError::Invalid => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD_INVALID, hayro::hayro_syntax::LoadPdfError::Decryption(error) => match error { hayro::hayro_syntax::DecryptionError::MissingIDEntry => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD_DECRYPTION_MISSING_ID_ENTRY, hayro::hayro_syntax::DecryptionError::PasswordProtected => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD_DECRYPTION_PASSWORD_PROTECTED, hayro::hayro_syntax::DecryptionError::InvalidEncryption => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD_DECRYPTION_INVALID_ENCRYPTION, hayro::hayro_syntax::DecryptionError::UnsupportedAlgorithm => crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD_DECRYPTION_UNSUPPORTED_ALGORITHM, } }; store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_LOAD,cause); });
    let pdf = match pdf_result {
        Ok(pdf) => pdf,
        Err(error) => {
            let _ = error;
            return None;
        }
    };
    let pages = pdf.pages();
    let page_count = match u32::try_from(pages.len()).inspect_err(|error| {
        let _ = error;
        store.record_failure(
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_PAGE_COUNT_RANGE,
            crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_PAGE_COUNT_RANGE,
        );
    }) {
        Ok(page_count) => page_count,
        Err(error) => {
            let _ = error;
            return None;
        }
    };
    let preview = pages.first().and_then(|page| {
        let (width, height) = page.render_dimensions();
        if !width.is_finite() {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONFINITE,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONFINITE,
            );
            return None;
        }
        if !height.is_finite() {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONFINITE,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONFINITE,
            );
            return None;
        }
        if width <= 0.0 {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONPOSITIVE,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_WIDTH_NONPOSITIVE,
            );
            return None;
        }
        if height <= 0.0 {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONPOSITIVE,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_HEIGHT_NONPOSITIVE,
            );
            return None;
        }
        let scale = PDF_PREVIEW_MAX_EDGE_PIXELS / width.max(height);
        let pixmap = hayro::render(
            page,
            &hayro::RenderCache::new(),
            &hayro::hayro_interpret::InterpreterSettings::default(),
            &hayro::RenderSettings::default(),
            &hayro::PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: hayro::vello_cpu::color::palette::css::WHITE,
            },
        );
        let rendered = image::RgbaImage::from_raw(
            u32::from(pixmap.width()),
            u32::from(pixmap.height()),
            pixmap.data_as_u8_slice().to_vec(),
        )
        .or_else(|| {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RGBA_BUFFER_INVALID,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_PDF_RGBA_BUFFER_INVALID,
            );
            None
        })?;
        encode_preview_jpeg(DynamicImage::ImageRgba8(rendered), store)
    });
    Some((page_count, preview))
}

fn encode_preview_jpeg(
    image: DynamicImage,
    store: &super::FilesStoreHandle,
) -> Option<FilePreviewJpeg> {
    let mut flattened = image::RgbImage::new(image.width(), image.height());
    for (target, source) in flattened.pixels_mut().zip(image.to_rgba8().pixels()) {
        let alpha = u16::from(source[3]);
        for channel in 0..3 {
            target[channel] =
                ((u16::from(source[channel]) * alpha + 255 * (255 - alpha)) / 255) as u8;
        }
    }
    for quality in PREVIEW_JPEG_QUALITIES {
        let mut bytes = Zeroizing::new(Vec::new());
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut *bytes, quality);
        let encoded = flattened.write_with_encoder(encoder).inspect_err(|error| {
            let cause = facets_runtime_foundation::ImageFailureSite::FilesRenditionJpegOutputEncode
                .class(
                    crate::IoFailureSite::FilesRenditionJpegOutputEncodeIo,
                    error,
                );
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_ENCODE,
                cause,
            );
        });
        if let Err(error) = encoded {
            let _ = error;
            return None;
        }
        if bytes.is_empty() {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_EMPTY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_EMPTY,
            );
        } else if bytes.len() as u64 > facets_store::FILE_PREVIEW_MAX_PLAINTEXT_BYTES {
            store.record_failure(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_OVER_LIMIT,
                crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_OVER_LIMIT,
            );
        } else {
            return Some(FilePreviewJpeg {
                bytes,
                pixel_width: flattened.width(),
                pixel_height: flattened.height(),
            });
        }
    }
    store.record_failure(
        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
        crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_LIMIT_EXHAUSTED,
        crate::RuntimeDiagnosticErrorClass::FILES_RENDITION_JPEG_OUTPUT_LIMIT_EXHAUSTED,
    );
    None
}
