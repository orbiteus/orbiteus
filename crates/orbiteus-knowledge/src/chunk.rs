//! Deterministic paragraph chunker (spec 35).

const MAX: usize = 1600;
const OVERLAP: usize = 200;

/// Normalize CRLF, collapse >2 blank lines, trim.
pub fn normalize(text: &str) -> String {
    let s = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    let mut blanks = 0u8;
    for line in s.lines() {
        if line.trim().is_empty() {
            blanks = blanks.saturating_add(1);
            if blanks <= 2 {
                out.push('\n');
            }
        } else {
            blanks = 0;
            out.push_str(line);
            out.push('\n');
        }
    }
    out.trim().to_string()
}

/// Split normalized text into overlapping chunks.
pub fn chunk(text: &str) -> Vec<String> {
    let text = normalize(text);
    if text.is_empty() {
        return Vec::new();
    }
    let paragraphs: Vec<&str> = text
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let mut raw: Vec<String> = Vec::new();
    let mut current = String::new();
    for p in paragraphs {
        for piece in split_long(p) {
            if current.is_empty() {
                current = piece;
                continue;
            }
            let next_len = current.len() + 1 + piece.len();
            if next_len <= MAX {
                current.push('\n');
                current.push_str(&piece);
            } else {
                raw.push(std::mem::take(&mut current));
                current = piece;
            }
        }
    }
    if !current.is_empty() {
        raw.push(current);
    }
    apply_overlap(raw)
}

fn split_long(p: &str) -> Vec<String> {
    if p.len() <= MAX {
        return vec![p.to_string()];
    }
    let mut out = Vec::new();
    let mut rest = p;
    while rest.len() > MAX {
        let window = &rest[..MAX];
        let cut = last_sentence_end(window)
            .or_else(|| window.rfind(' '))
            .filter(|&i| i > 0)
            .unwrap_or(MAX);
        let (head, tail) = rest.split_at(cut);
        out.push(head.trim().to_string());
        rest = tail.trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

fn last_sentence_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 1 {
        i -= 1;
        if matches!(bytes[i - 1], b'.' | b'!' | b'?') && bytes[i] == b' ' {
            return Some(i);
        }
    }
    None
}

fn apply_overlap(raw: Vec<String>) -> Vec<String> {
    if raw.len() <= 1 {
        return raw;
    }
    let mut out = Vec::with_capacity(raw.len());
    out.push(raw[0].clone());
    for i in 1..raw.len() {
        let prefix = overlap_prefix(&raw[i - 1]);
        if prefix.is_empty() {
            out.push(raw[i].clone());
        } else {
            out.push(format!("{prefix}\n{}", raw[i]));
        }
    }
    out
}

fn overlap_prefix(prev: &str) -> String {
    if prev.is_empty() {
        return String::new();
    }
    let mut start = prev.len().saturating_sub(OVERLAP);
    while start < prev.len() && !prev.is_char_boundary(start) {
        start += 1;
    }
    let slice = &prev[start..];
    if let Some(i) = slice.find(char::is_whitespace) {
        slice[i..].trim_start().to_string()
    } else {
        slice.to_string()
    }
}

/// `ceil(chars / 4)`.
pub fn token_estimate(s: &str) -> i32 {
    let n = s.chars().count();
    i32::try_from(n.div_ceil(4)).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_input_boundaries_and_overlap() {
        let p1 = "A".repeat(100);
        let p2 = "B".repeat(100);
        let long = format!("{p1}. {p2}. More words here.");
        let para = "x".repeat(1700);
        let text = format!("{long}\n\n{para}\n\nTail paragraph.");
        let chunks = chunk(&text);
        assert!(chunks.len() >= 2, "{chunks:?}");
        assert!(chunks[0].contains(&p1));
        let joined: String = chunks.concat();
        assert!(joined.contains("Tail paragraph."));
        if chunks.len() > 1 {
            let prev = &chunks[0];
            let next = &chunks[1];
            let pref = overlap_prefix(prev);
            if !pref.is_empty() {
                assert!(next.starts_with(&pref) || next.contains(&pref));
            }
        }
        for c in &chunks {
            assert!(c.len() <= MAX + OVERLAP + 10, "len {}", c.len());
        }
    }

    #[test]
    fn empty_after_normalize() {
        assert!(chunk("  \n\n  ").is_empty());
    }
}
