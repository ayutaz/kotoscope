//! DOCX text extraction: `word/document.xml` `w:t` runs, one line per paragraph.

use std::io::{Cursor, Read};

use kotoscope_core::{KotoError, Result};
use quick_xml::events::Event;
use quick_xml::Reader;

const DOCUMENT_XML: &str = "word/document.xml";

/// Extract the body text of a DOCX file.
///
/// The decompressed size of `word/document.xml` is bounded by `max_decompressed_bytes`
/// (zip-bomb guard); exceeding it returns an [`kotoscope_core::ErrorCode::LimitExceeded`]
/// error. Malformed archives or XML return [`kotoscope_core::ErrorCode::Parse`].
pub(crate) fn extract_docx_text(bytes: &[u8], max_decompressed_bytes: u64) -> Result<String> {
    let xml = read_document_xml(bytes, max_decompressed_bytes)?;
    text_from_document_xml(&xml)
}

fn read_document_xml(bytes: &[u8], limit: u64) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|e| KotoError::parse(format!("not a DOCX (zip) file: {e}")).with_source(e))?;
    let entry = archive
        .by_name(DOCUMENT_XML)
        .map_err(|e| KotoError::parse(format!("DOCX has no {DOCUMENT_XML}: {e}")).with_source(e))?;
    if entry.size() > limit {
        return Err(too_large(limit));
    }
    // The declared size can lie, so bound the actual read as well.
    let mut xml = Vec::new();
    entry
        .take(limit.saturating_add(1))
        .read_to_end(&mut xml)
        .map_err(|e| {
            KotoError::parse(format!("cannot decompress {DOCUMENT_XML}: {e}")).with_source(e)
        })?;
    if xml.len() as u64 > limit {
        return Err(too_large(limit));
    }
    Ok(xml)
}

fn too_large(limit: u64) -> KotoError {
    KotoError::limit_exceeded(format!(
        "{DOCUMENT_XML} decompresses to more than {limit} bytes"
    ))
}

fn text_from_document_xml(xml: &[u8]) -> Result<String> {
    let mut reader = Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut out = String::new();
    let mut in_text = 0usize;
    loop {
        let event = reader
            .read_event_into(&mut buf)
            .map_err(|e| xml_error(&reader, e))?;
        match event {
            Event::Start(e) => {
                if e.local_name().as_ref() == "t" {
                    in_text += 1;
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_text = in_text.saturating_sub(1),
                "p" => out.push('\n'),
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => out.push('\t'),
                "br" | "cr" => out.push('\n'),
                "p" => out.push('\n'),
                _ => {}
            },
            Event::Text(t) if in_text > 0 => out.push_str(&t),
            // `&amp;` and `&#38;` arrive as separate events between text pieces.
            Event::GeneralRef(r) if in_text > 0 => match r.resolve_char_ref() {
                Ok(Some(c)) => out.push(c),
                Ok(None) => match quick_xml::escape::resolve_xml_entity(&r) {
                    Some(s) => out.push_str(s),
                    None => {
                        return Err(KotoError::parse(format!(
                            "malformed {DOCUMENT_XML} at byte {}: unknown entity &{};",
                            reader.buffer_position(),
                            &*r
                        )))
                    }
                },
                Err(e) => return Err(xml_error(&reader, e)),
            },
            Event::CData(t) if in_text > 0 => out.push_str(&t),
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    if in_text > 0 {
        return Err(KotoError::parse("DOCX XML ended inside a text run"));
    }
    Ok(out)
}

fn xml_error<R>(reader: &Reader<R>, e: quick_xml::Error) -> KotoError {
    KotoError::parse(format!(
        "malformed {DOCUMENT_XML} at byte {}: {e}",
        reader.buffer_position()
    ))
    .with_source(e)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use kotoscope_core::ErrorCode;
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;

    /// Build a DOCX-like zip whose `word/document.xml` is `xml`.
    pub(crate) fn docx_with_document_xml(xml: &[u8]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        w.start_file("[Content_Types].xml", opts).unwrap();
        w.write_all(b"<?xml version=\"1.0\"?><Types/>").unwrap();
        w.start_file("word/document.xml", opts).unwrap();
        w.write_all(xml).unwrap();
        w.finish().unwrap().into_inner()
    }

    pub(crate) fn paragraphs_xml(paragraphs: &[&str]) -> String {
        let mut body = String::new();
        for p in paragraphs {
            body.push_str(&format!("<w:p><w:r><w:t>{p}</w:t></w:r></w:p>"));
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
             <w:body>{body}</w:body></w:document>"
        )
    }

    #[test]
    fn extracts_paragraphs_as_lines() {
        let xml = paragraphs_xml(&["業務要件 KotoScope", "第二段落"]);
        let docx = docx_with_document_xml(xml.as_bytes());
        let text = extract_docx_text(&docx, 1 << 20).unwrap();
        assert_eq!(text.trim_end(), "業務要件 KotoScope\n第二段落");
    }

    #[test]
    fn joins_runs_and_unescapes_entities() {
        let xml = "<w:document xmlns:w=\"w\"><w:body><w:p>\
                   <w:r><w:t>Tom</w:t></w:r><w:r><w:t xml:space=\"preserve\"> &amp; </w:t></w:r>\
                   <w:r><w:t>Jerry</w:t></w:r><w:r><w:tab/><w:t>x</w:t></w:r></w:p></w:body></w:document>";
        let docx = docx_with_document_xml(xml.as_bytes());
        assert_eq!(
            extract_docx_text(&docx, 1 << 20).unwrap().trim_end(),
            "Tom & Jerry\tx"
        );
    }

    #[test]
    fn ignores_text_outside_w_t() {
        let xml = "<w:document xmlns:w=\"w\"><w:body><w:p><w:r>\
                   <w:instrText>HYPERLINK secret</w:instrText><w:t>visible</w:t></w:r></w:p></w:body></w:document>";
        let docx = docx_with_document_xml(xml.as_bytes());
        assert_eq!(
            extract_docx_text(&docx, 1 << 20).unwrap().trim_end(),
            "visible"
        );
    }

    #[test]
    fn zip_bomb_is_rejected_by_decompressed_limit() {
        // 8 MiB of highly compressible XML; compressed it is only a few KiB.
        let mut xml = paragraphs_xml(&["head"]).into_bytes();
        xml.extend(std::iter::repeat_n(b' ', 8 * 1024 * 1024));
        let docx = docx_with_document_xml(&xml);
        assert!(
            docx.len() < 64 * 1024,
            "fixture should compress well: {}",
            docx.len()
        );
        let err = extract_docx_text(&docx, 1024 * 1024).unwrap_err();
        assert_eq!(err.code, ErrorCode::LimitExceeded);
    }

    #[test]
    fn not_a_zip_is_parse_error() {
        let err = extract_docx_text(b"definitely not a zip", 1 << 20).unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
    }

    #[test]
    fn missing_document_xml_is_parse_error() {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        w.start_file("other.xml", SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"<x/>").unwrap();
        let bytes = w.finish().unwrap().into_inner();
        let err = extract_docx_text(&bytes, 1 << 20).unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
    }

    #[test]
    fn malformed_xml_is_parse_error() {
        let docx = docx_with_document_xml(b"<w:document><w:t>unterminated &bogus; </w:document>");
        let err = extract_docx_text(&docx, 1 << 20).unwrap_err();
        assert_eq!(err.code, ErrorCode::Parse);
    }
}
