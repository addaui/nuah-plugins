// SPDX-License-Identifier: Apache-2.0
//! What a file is, from its first bytes where they say. A declared type is never trusted for anything a browser might run
//! or render as something else; the name only chooses between kinds of text and of office document.

/// The kinds a person filters by.
pub const KINDS: [&str; 5] = ["image", "document", "data", "audio", "other"];

pub const UNKNOWN: &str = "application/octet-stream";

fn magic(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE" {
        Some("audio/wav")
    } else if b.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if b.starts_with(b"ID3") {
        Some("audio/mpeg")
    } else if b.starts_with(b"OggS") {
        Some("audio/ogg")
    } else {
        None
    }
}

/// Text: no zero byte, and valid UTF-8 but for a character the end of the first piece may have cut.
fn is_text(b: &[u8]) -> bool {
    !b.contains(&0) && std::str::from_utf8(b).map_or_else(|e| e.error_len().is_none() && e.valid_up_to() > 0, |_| true)
}

fn extension(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

pub fn detect(name: &str, declared: &str, first: &[u8]) -> String {
    if let Some(found) = magic(first) {
        return found.to_string();
    }
    let declared = declared.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let ext = extension(name);
    // sound containers share their bytes with video; an audio label changes nothing a browser would run
    if declared.starts_with("audio/") && declared.len() < 60 && declared.chars().all(|c| c.is_ascii_alphanumeric() || "/-+.".contains(c)) {
        return declared;
    }
    // a video, from its container's first bytes: the browser plays it from a blob and does not run it
    if first.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
        return "video/webm".to_string();
    }
    if first.len() >= 12 && &first[4..8] == b"ftyp" && [&b"isom"[..], b"iso2", b"mp41", b"mp42", b"avc1", b"dash", b"M4V "].contains(&&first[8..12]) {
        return "video/mp4".to_string();
    }
    if first.starts_with(b"PK\x03\x04") {
        let office = match ext.as_str() {
            "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "odt" => "application/vnd.oasis.opendocument.text",
            "ods" => "application/vnd.oasis.opendocument.spreadsheet",
            "odp" => "application/vnd.oasis.opendocument.presentation",
            _ => "application/zip",
        };
        return office.to_string();
    }
    // a picture or a PDF that does not start like one is not one
    if declared.starts_with("image/") && declared != "image/svg+xml" || declared == "application/pdf" {
        return UNKNOWN.to_string();
    }
    // what is called text and holds no zero byte is text, whatever its encoding
    if is_text(first) || declared.starts_with("text/") && !first.contains(&0) {
        let kind = match (ext.as_str(), declared.as_str()) {
            ("md" | "markdown", _) | (_, "text/markdown" | "text/x-markdown") => "text/markdown",
            ("csv", _) | (_, "text/csv") => "text/csv",
            ("json", _) | (_, "application/json") => "application/json",
            (_, "text/plain") => "text/plain",
            ("tsv", _) => "text/tab-separated-values",
            ("xml", _) => "application/xml",
            _ => "text/plain",
        };
        return kind.to_string();
    }
    UNKNOWN.to_string()
}

pub fn kind(mime: &str) -> &'static str {
    match mime {
        "text/csv" | "text/tab-separated-values" | "application/json" | "application/xml" => "data",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" | "application/vnd.oasis.opendocument.spreadsheet" => "data",
        "application/pdf" => "document",
        m if m.starts_with("image/") => "image",
        m if m.starts_with("audio/") => "audio",
        m if m.starts_with("text/") => "document",
        m if m.contains("officedocument") || m.contains("opendocument") => "document",
        _ => "other",
    }
}
