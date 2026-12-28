//! Sanitization, URL/file-path allowlist validation, and bounded template interpolation
//! for the declarative sandboxed Custom Widget SDK.

use serde_json::Value;

use crate::custom_sdk::CustomWidgetError;

pub const MAX_MANIFEST_BYTES: usize = 16_384;
pub const MAX_PAYLOAD_BYTES: usize = 32_768;
pub const MAX_TIMEOUT_MS: u32 = 3_000;
pub const MIN_TIMEOUT_MS: u32 = 100;
pub const MIN_POLL_INTERVAL_SECS: u32 = 5;
pub const MAX_POLL_INTERVAL_SECS: u32 = 3_600;
pub const MAX_TEMPLATE_LEN: usize = 64;
pub const MAX_RENDERED_LEN: usize = 48;

const FORBIDDEN_SCRIPT_PATTERNS: &[&str] = &[
    "<script",
    "javascript:",
    "vbscript:",
    "data:text/html",
    "eval(",
    "powershell",
    "cmd.exe",
    "mshta",
    "wscript",
    "cscript",
    "${",
];

/// Safe bounded template renderer interpolating `{{key}}` tokens against a JSON object.
pub fn render_safe_template(template: &str, payload: &Value) -> String {
    let mut out = String::with_capacity(template.len().min(MAX_RENDERED_LEN));
    let mut rest = template;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 2..];
        if let Some(close) = after_open.find("}}") {
            let key = after_open[..close].trim();
            if let Some(val) = lookup_json_path(payload, key) {
                out.push_str(&val);
            } else {
                out.push('—');
            }
            rest = &after_open[close + 2..];
        } else {
            out.push_str(&rest[open..]);
            rest = "";
            break;
        }
        if out.chars().count() >= MAX_RENDERED_LEN {
            break;
        }
    }
    out.push_str(rest);
    strip_controls(&out, MAX_RENDERED_LEN)
}

fn lookup_json_path(root: &Value, path: &str) -> Option<String> {
    if path.is_empty() || path.len() > 48 {
        return None;
    }
    let mut cur = root;
    for part in path.split('.').take(4) {
        if !part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return None;
        }
        cur = cur.get(part)?;
    }
    match cur {
        Value::String(s) => Some(strip_controls(s, 32)),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(if *b { "ON" } else { "OFF" }.into()),
        _ => None,
    }
}

pub(crate) fn strip_controls(input: &str, max_chars: usize) -> String {
    input
        .chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_string()
}

pub(crate) fn reject_unsafe_patterns(input: &str) -> Result<(), CustomWidgetError> {
    let lower = input.to_ascii_lowercase();
    for &pat in FORBIDDEN_SCRIPT_PATTERNS {
        if lower.contains(pat) {
            return Err(CustomWidgetError::UnsafeContent(pat));
        }
    }
    Ok(())
}

/// Validates that `path` is a safe local `.json` file (no UNC, traversal, null bytes, or Windows dir).
pub fn is_safe_local_json_path(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 260 || raw.contains('\0') {
        return false;
    }
    if raw.starts_with(r"\\") || raw.starts_with("//") || raw.contains("..") {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    if !lower.ends_with(".json") {
        return false;
    }
    if lower.contains("\\windows\\") || lower.contains("/windows/") {
        return false;
    }
    let bytes = raw.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

/// Validates that `url` targets strictly `http://127.0.0.1`, `http://localhost`, or `http://[::1]`.
pub fn is_safe_loopback_http_url(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 256 || raw.contains('\0') || raw.contains('@') {
        return false;
    }
    let lower = raw.to_ascii_lowercase();
    if lower.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = lower.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    if let Some(port_or_empty) = authority.strip_prefix("127.0.0.1") {
        return valid_optional_port(port_or_empty);
    }
    if let Some(port_or_empty) = authority.strip_prefix("localhost") {
        return valid_optional_port(port_or_empty);
    }
    if let Some(port_or_empty) = authority.strip_prefix("[::1]") {
        return valid_optional_port(port_or_empty);
    }
    false
}

fn valid_optional_port(suffix: &str) -> bool {
    if suffix.is_empty() {
        return true;
    }
    let Some(port_str) = suffix.strip_prefix(':') else {
        return false;
    };
    matches!(port_str.parse::<u16>(), Ok(p) if p >= 1024)
}
