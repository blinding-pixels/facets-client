use std::fmt::Write as _;

use yrs::{
    types::text::YChange, updates::decoder::Decode, Any, Doc, GetString, Map, Out, ReadTxn, Text,
    Transact, Update, XmlElementRef, XmlFragment, XmlOut, XmlTextRef,
};

use crate::StoreError;

use crate::sync::document_file_references::{
    DOCUMENT_META_COLLECTION, DOCUMENT_PROSEMIRROR_COLLECTION,
};
const TEXT_BLOCK_NODES: [&str; 3] = ["paragraph", "heading", "code_block"];
const HARD_BREAK_NODE: &str = "hard_break";
const BLOCK_SEPARATOR: &str = "\n\n";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSearchText {
    pub title: String,
    pub body: String,
}

pub fn document_search_text_in_ydoc_state(state: &[u8]) -> Result<DocumentSearchText, StoreError> {
    let doc = Doc::new();
    doc.transact_mut()
        .apply_update(
            Update::decode_v1(state).map_err(|error| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::DocumentSearchRead(
                    crate::StoreYdocReadFailure::from_read_error(&error),
                ),
            })?,
        )
        .map_err(
            |yrs::error::UpdateError::InvalidParent(..)| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            },
        )?;
    let transaction = doc.transact();
    let title = transaction
        .get_map(DOCUMENT_META_COLLECTION)
        .and_then(|meta| match meta.get(&transaction, "title") {
            Some(Out::Any(Any::String(title))) => Some(javascript_trim(&title).to_string()),
            _ => None,
        })
        .unwrap_or_default();
    let mut blocks = Vec::new();
    if let Some(fragment) = transaction.get_xml_fragment(DOCUMENT_PROSEMIRROR_COLLECTION) {
        for node in fragment.children(&transaction) {
            collect_block_text(&transaction, node, &mut blocks);
        }
    }
    let body = blocks
        .iter()
        .map(|block| javascript_trim(block))
        .filter(|block| !block.is_empty())
        .collect::<Vec<_>>()
        .join(BLOCK_SEPARATOR);
    Ok(DocumentSearchText { title, body })
}

fn collect_block_text<T: ReadTxn>(transaction: &T, node: XmlOut, blocks: &mut Vec<String>) {
    let XmlOut::Element(element) = node else {
        return;
    };
    if TEXT_BLOCK_NODES.contains(&element.tag().as_ref()) {
        blocks.push(inline_children_text(transaction, &element));
        return;
    }
    for child in element.children(transaction) {
        collect_block_text(transaction, child, blocks);
    }
}

fn inline_children_text<T: ReadTxn>(transaction: &T, element: &XmlElementRef) -> String {
    let mut text = String::new();
    for child in element.children(transaction) {
        match child {
            XmlOut::Text(run) => text.push_str(&formatted_run_text(transaction, &run)),
            XmlOut::Element(inline) if inline.tag().as_ref() == HARD_BREAK_NODE => text.push('\n'),
            XmlOut::Element(inline) => text.push_str(&inline_children_text(transaction, &inline)),
            XmlOut::Fragment(_) => {}
        }
    }
    text
}

fn formatted_run_text<T: ReadTxn>(transaction: &T, run: &XmlTextRef) -> String {
    let mut text = String::new();
    for delta in run.diff(transaction, YChange::identity) {
        let mut marks = delta
            .attributes
            .iter()
            .flat_map(|attributes| attributes.iter())
            .map(|(name, value)| {
                let mut attributes = match value {
                    Any::Map(attributes) => attributes.iter().collect::<Vec<_>>(),
                    _ => Vec::new(),
                };
                attributes.sort_by(|left, right| left.0.cmp(right.0));
                (name.as_ref(), attributes)
            })
            .collect::<Vec<_>>();
        marks.sort_by(|left, right| left.0.cmp(right.0));
        for (name, attributes) in &marks {
            text.push('<');
            text.push_str(name);
            for (key, value) in attributes {
                let _ = write!(text, " {key}=\"{}\"", javascript_string(value));
            }
            text.push('>');
        }
        match &delta.insert {
            Out::Any(value) => text.push_str(&javascript_string(value)),
            Out::YText(inner) => text.push_str(&inner.get_string(transaction)),
            _ => {}
        }
        for (name, _) in marks.iter().rev() {
            let _ = write!(text, "</{name}>");
        }
    }
    text
}

fn javascript_string(value: &Any) -> String {
    match value {
        Any::Null => "null".to_string(),
        Any::Undefined => "undefined".to_string(),
        Any::Bool(value) => value.to_string(),
        Any::Number(yrs::any::Number::Int(value)) => value.to_string(),
        Any::Number(yrs::any::Number::Float(value)) => javascript_number(*value),
        Any::String(value) => value.to_string(),
        Any::Buffer(bytes) => bytes
            .iter()
            .map(u8::to_string)
            .collect::<Vec<_>>()
            .join(","),
        Any::Array(values) => values
            .iter()
            .map(|value| match value {
                Any::Null | Any::Undefined => String::new(),
                other => javascript_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Any::Map(_) => "[object Object]".to_string(),
    }
}

fn javascript_number(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_string()
    } else if value.is_infinite() {
        if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string()
    } else if value == 0.0 {
        "0".to_string()
    } else if value == value.trunc() && value.abs() < 1e21 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

fn javascript_trim(value: &str) -> &str {
    value.trim_matches(|character: char| {
        matches!(
            character,
            '\u{9}'..='\u{D}'
                | ' '
                | '\u{A0}'
                | '\u{1680}'
                | '\u{2000}'..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
        )
    })
}
