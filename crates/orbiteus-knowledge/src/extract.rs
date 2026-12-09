//! Text extraction by MIME / extension.

use crate::error::KnowledgeError;

/// Resolve MIME from header or filename.
pub fn resolve_mime(header: Option<&str>, filename: &str) -> Result<&'static str, KnowledgeError> {
    let h = header.unwrap_or("").trim().to_ascii_lowercase();
    let mime = if h.is_empty() || h == "application/octet-stream" {
        from_ext(filename)
    } else {
        Some(h.as_str())
    };
    match mime {
        Some("text/plain") => Ok("text/plain"),
        Some("text/markdown") | Some("text/x-markdown") => Ok("text/markdown"),
        Some("text/csv") => Ok("text/csv"),
        Some("application/json") => Ok("application/json"),
        Some("text/html") => Ok("text/html"),
        Some("application/pdf") => Ok("application/pdf"),
        _ => Err(KnowledgeError::UnsupportedFormat),
    }
}

fn from_ext(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".txt") {
        Some("text/plain")
    } else if lower.ends_with(".md") {
        Some("text/markdown")
    } else if lower.ends_with(".csv") {
        Some("text/csv")
    } else if lower.ends_with(".json") {
        Some("application/json")
    } else if lower.ends_with(".html") || lower.ends_with(".htm") {
        Some("text/html")
    } else if lower.ends_with(".pdf") {
        Some("application/pdf")
    } else {
        None
    }
}

/// Extract UTF-8 text for a supported MIME type.
pub fn extract(mime: &str, bytes: &[u8]) -> Result<String, KnowledgeError> {
    match mime {
        "text/plain" | "text/markdown" | "text/csv" => {
            Ok(String::from_utf8_lossy(bytes).into_owned())
        }
        "application/json" => {
            let s = String::from_utf8_lossy(bytes);
            match serde_json::from_str::<serde_json::Value>(&s) {
                Ok(v) => Ok(serde_json::to_string_pretty(&v).unwrap_or(s.into_owned())),
                Err(_) => Ok(s.into_owned()),
            }
        }
        "text/html" => {
            let s = String::from_utf8_lossy(bytes);
            html2text::from_read(s.as_bytes(), 120)
                .map_err(|e| KnowledgeError::Extract(e.to_string()))
        }
        "application/pdf" => pdf_extract::extract_text_from_mem(bytes)
            .map_err(|e| KnowledgeError::Extract(e.to_string())),
        _ => Err(KnowledgeError::UnsupportedFormat),
    }
}
