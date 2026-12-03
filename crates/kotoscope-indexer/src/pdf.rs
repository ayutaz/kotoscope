//! PDF text extraction via `pdf-extract`, with panics turned into errors.

use std::panic::{catch_unwind, AssertUnwindSafe};

use kotoscope_core::{KotoError, Result};

/// Extract text from a PDF.
///
/// `pdf-extract` can panic on malformed input; panics are caught with
/// [`std::panic::catch_unwind`] and returned as [`kotoscope_core::ErrorCode::Parse`]
/// errors so that the caller records them as a skipped file.
pub(crate) fn extract_pdf_text(bytes: &[u8]) -> Result<String> {
    match catch_unwind(AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(bytes)
    })) {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(KotoError::parse(format!("cannot extract PDF text: {e}"))),
        Err(payload) => Err(KotoError::parse(format!(
            "PDF parser panicked: {}",
            panic_message(payload.as_ref())
        ))),
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Document, Object, Stream};

    /// Build a one-page PDF that shows `text` in Helvetica.
    pub(crate) fn pdf_with_text(text: &str) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 24.into()]),
                Operation::new("Td", vec![72.into(), 700.into()]),
                Operation::new("Tj", vec![Object::string_literal(text)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn extracts_text_from_generated_pdf() {
        let pdf = pdf_with_text("KotoScope Roadmap Milestone");
        let text = extract_pdf_text(&pdf).unwrap();
        assert!(text.contains("KotoScope Roadmap Milestone"), "{text:?}");
    }

    #[test]
    fn garbage_is_parse_error_not_panic() {
        let err = extract_pdf_text(b"%PDF-1.7\n this is not really a pdf").unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
    }

    #[test]
    fn truncated_pdf_is_parse_error_not_panic() {
        let pdf = pdf_with_text("truncated");
        let err = extract_pdf_text(&pdf[..pdf.len() / 2]).unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
    }
}
