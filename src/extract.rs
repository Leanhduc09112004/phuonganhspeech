use std::io::{Cursor, Read};
use std::process::Command;

/// Extract plain text from uploaded `.txt`, `.docx`, `.doc`, or `.pdf` files.
pub fn extract_document_text(filename: &str, bytes: &[u8]) -> Result<String, String> {
    if bytes.is_empty() {
        return Err("File tải lên bị rỗng.".to_string());
    }

    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase();

    let raw = match ext.as_str() {
        "txt" | "md" => extract_txt(bytes),
        "docx" => extract_docx(bytes)?,
        "pdf" => extract_pdf(bytes)?,
        "doc" => extract_doc(bytes)?,
        _ => {
            // Try magic-byte detection if extension is missing or unusual
            if bytes.starts_with(b"%PDF") {
                extract_pdf(bytes)?
            } else if bytes.starts_with(b"PK\x03\x04") {
                extract_docx(bytes)?
            } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
                extract_doc(bytes)?
            } else {
                return Err(
                    "Định dạng file chưa được hỗ trợ. Vui lòng chọn file .pdf, .docx, .doc hoặc .txt 🌸"
                        .to_string(),
                );
            }
        }
    };

    let cleaned = clean_extracted_text(&raw);
    if cleaned.is_empty() {
        return Err(
            "Không quét được chữ nào từ file này (nếu là PDF dạng ảnh scan thì bạn hãy copy chữ dán vào nhé 🌸)."
                .to_string(),
        );
    }

    Ok(cleaned)
}

fn extract_txt(bytes: &[u8]) -> String {
    // Handle UTF-8 BOM if present
    let data = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    String::from_utf8_lossy(data).into_owned()
}

fn extract_pdf(bytes: &[u8]) -> Result<String, String> {
    // Catch any panic from malformed PDFs so the server stays healthy
    let owned = bytes.to_vec();
    let result = std::panic::catch_unwind(move || pdf_extract::extract_text_from_mem(&owned));
    match result {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(format!("Không đọc được file PDF này: {e}")),
        Err(_) => Err("File PDF có cấu trúc không tương thích hoặc bị mã hóa.".to_string()),
    }
}

fn extract_docx(bytes: &[u8]) -> Result<String, String> {
    let cursor = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor)
        .map_err(|_| "File .docx không hợp lệ hoặc bị hỏng.".to_string())?;

    let mut xml = String::new();
    {
        let mut doc_xml = archive
            .by_name("word/document.xml")
            .map_err(|_| "Không tìm thấy nội dung văn bản trong file .docx.".to_string())?;
        doc_xml
            .read_to_string(&mut xml)
            .map_err(|e| format!("Lỗi đọc nội dung .docx: {e}"))?;
    }

    Ok(parse_word_xml(&xml))
}

/// Lightweight parser for OOXML `word/document.xml` preserving paragraph breaks, tabs, and entities.
fn parse_word_xml(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len() / 4);
    let bytes = xml.as_bytes();
    let mut i = 0;
    let mut in_text_tag = false;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if let Some(rel_end) = xml[i..].find('>') {
                let tag = &xml[i + 1..i + rel_end];
                let trimmed = tag.trim();

                if trimmed.starts_with("w:t")
                    && !trimmed.starts_with("w:tbl")
                    && !trimmed.starts_with("w:tr")
                    && !trimmed.starts_with("w:tc")
                    && !trimmed.starts_with("w:tab")
                    && !trimmed.ends_with('/')
                {
                    in_text_tag = true;
                } else if trimmed == "/w:t" {
                    in_text_tag = false;
                } else if trimmed == "/w:p" || trimmed.starts_with("w:br") || trimmed.starts_with("w:cr") {
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                } else if trimmed.starts_with("w:tab") {
                    out.push(' ');
                }

                i += rel_end + 1;
                continue;
            }
        }

        if in_text_tag {
            if let Some(next_lt) = xml[i..].find('<') {
                let raw_chunk = &xml[i..i + next_lt];
                out.push_str(&decode_xml_entities(raw_chunk));
                i += next_lt;
                continue;
            } else {
                out.push_str(&decode_xml_entities(&xml[i..]));
                break;
            }
        } else {
            i += 1;
        }
    }

    out
}

fn decode_xml_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            match entity {
                "amp" => out.push('&'),
                "lt" => out.push('<'),
                "gt" => out.push('>'),
                "quot" => out.push('"'),
                "apos" => out.push('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    if let Ok(code) = u32::from_str_radix(&entity[2..], 16) {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                _ if entity.starts_with('#') => {
                    if let Ok(code) = entity[1..].parse::<u32>() {
                        if let Some(ch) = char::from_u32(code) {
                            out.push(ch);
                        }
                    }
                }
                _ => {
                    out.push('&');
                    out.push_str(entity);
                    out.push(';');
                }
            }
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Extract text from legacy Word 97-2003 `.doc` binary files.
/// Uses `antiword` (installed in Docker image on Render) for full fidelity,
/// with a pure-Rust readable-text fallback when `antiword` is not installed.
fn extract_doc(bytes: &[u8]) -> Result<String, String> {
    // Write to a unique temp file and invoke `antiword` if available
    let tmp_path = std::env::temp_dir().join(format!(
        "pa_doc_{}_{}.doc",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));

    if std::fs::write(&tmp_path, bytes).is_ok() {
        let cmd_res = Command::new("antiword")
            .arg("-w")
            .arg("0")
            .arg(&tmp_path)
            .output();
        let _ = std::fs::remove_file(&tmp_path);

        if let Ok(output) = cmd_res {
            if output.status.success() {
                let txt = String::from_utf8_lossy(&output.stdout).into_owned();
                if !txt.trim().is_empty() {
                    return Ok(txt);
                }
            }
        }
    }

    // Fallback: extract printable ASCII/Latin runs from legacy binary .doc
    let mut runs = Vec::new();
    let mut current = String::new();
    for &b in bytes {
        if (0x20..=0x7E).contains(&b) {
            current.push(b as char);
        } else if matches!(b, b'\r' | b'\n' | b'\t') {
            if !current.ends_with(' ') && !current.is_empty() {
                current.push(' ');
            }
        } else {
            let trimmed = current.trim();
            if trimmed.len() >= 25 && trimmed.contains(' ') {
                let alpha = trimmed.chars().filter(|c| c.is_ascii_alphabetic()).count();
                if alpha * 100 / trimmed.len() >= 65 {
                    runs.push(trimmed.to_string());
                }
            }
            current.clear();
        }
    }

    if runs.is_empty() {
        return Err(
            "Không đọc được file .doc cũ này — bạn hãy lưu lại sang .docx hoặc .pdf rồi tải lên nhé 🌸"
                .to_string(),
        );
    }

    Ok(runs.join("\n"))
}

fn clean_extracted_text(input: &str) -> String {
    let mut lines = Vec::new();
    for line in input.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let normalized = line
            .chars()
            .map(|c| {
                if c.is_control() && c != '\n' && c != '\t' {
                    ' '
                } else {
                    c
                }
            })
            .collect::<String>();
        let trimmed = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
        if !trimmed.is_empty() {
            lines.push(trimmed);
        }
    }
    lines.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docx_xml_paragraphs_and_entities() {
        let xml = r#"<w:document><w:body><w:p><w:r><w:t>Hello &amp; welcome to C1.</w:t></w:r></w:p><w:p><w:r><w:t>Second paragraph.</w:t></w:r></w:p></w:body></w:document>"#;
        let parsed = clean_extracted_text(&parse_word_xml(xml));
        assert_eq!(parsed, "Hello & welcome to C1.\n\nSecond paragraph.");
    }
}
