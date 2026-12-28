use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// Soft architectural warning threshold from `AGENTS.md` §5.
pub const MODULE_SOFT_WARN_LOC: usize = 500;

/// Hard refactoring limit from `AGENTS.md` §5 for all new/non-legacy production Rust modules.
pub const MODULE_HARD_LIMIT_LOC: usize = 800;

/// Pre-existing `v8.4.9` legacy production modules exceeding 800 LOC that remain scheduled
/// for incremental cleanup. Retired/decomposed `v8.4.9` monoliths (`aurora-app/src/bridge.rs`,
/// `aurora-app/src/main.rs`, `aurora-app/src/webview_host.rs`, `aurora-app/src/actions.rs`,
/// `aurora-render/src/painter.rs`) have been removed and are now strictly subject to the 800-LOC cap.
pub const LEGACY_OVER_BUDGET_FILES: &[&str] = &[
    "aurora-core/src/models.rs",
    "aurora-core/src/calc.rs",
    "aurora-core/src/tokens.rs",
    "aurora-setup/src/main.rs",
    "aurora-storage/src/updater.rs",
    "aurora-win32/src/appbar.rs",
    "aurora-win32/src/audio.rs",
    "aurora-win32/src/hardware_osd.rs",
    "aurora-win32/src/hooks_and_overlays.rs",
    "aurora-win32/src/jump_lists.rs",
    "aurora-win32/src/media.rs",
    "aurora-win32/src/notifications.rs",
    "aurora-win32/src/privacy_and_metrics.rs",
    "aurora-win32/src/productivity.rs",
    "aurora-win32/src/shell_extras.rs",
    "aurora-win32/src/tray_menu.rs",
    "aurora-win32/src/tray_proxy.rs",
    "aurora-win32/src/windows_catalog.rs",
];

/// Legacy primary monoliths (`aurora-app/src/bridge.rs` and `main.rs` were decomposed in v9.0.0).
pub const PRIMARY_LEGACY_MONOLITHS: &[&str] = &[];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileLocMetric {
    pub rel_path: String,
    pub prod_loc: usize,
    pub total_loc: usize,
    pub is_primary_monolith: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanicViolation {
    pub rel_path: String,
    pub line: usize,
    pub pattern: &'static str,
    pub snippet: String,
}

#[derive(Debug, Clone, Default)]
pub struct WorkspaceScanReport {
    pub total_files: usize,
    pub legacy_monoliths: Vec<FileLocMetric>,
    pub soft_loc_warnings: Vec<FileLocMetric>,
    pub hard_loc_violations: Vec<FileLocMetric>,
    pub panic_violations: Vec<PanicViolation>,
}

impl WorkspaceScanReport {
    pub fn has_failures(&self) -> bool {
        !self.hard_loc_violations.is_empty() || !self.panic_violations.is_empty()
    }
}

pub fn is_legacy_over_budget(rel_path: &str) -> bool {
    LEGACY_OVER_BUDGET_FILES.contains(&rel_path)
}

pub fn is_primary_monolith(rel_path: &str) -> bool {
    PRIMARY_LEGACY_MONOLITHS.contains(&rel_path)
}

/// Scans every production `.rs` file under `aurora-rs/crates/**/src/**/*.rs`.
pub fn scan_workspace(crates_dir: &Path) -> Result<WorkspaceScanReport> {
    let mut rs_files = Vec::new();
    collect_crate_src_files(crates_dir, &mut rs_files)?;
    rs_files.sort();

    let mut report = WorkspaceScanReport::default();
    for file_path in rs_files {
        let rel_path = normalize_rel_path(crates_dir, &file_path);
        let src = std::fs::read_to_string(&file_path)
            .with_context(|| format!("Failed reading {}", file_path.display()))?;
        report.total_files += 1;
        analyze_file_into_report(&rel_path, &src, &mut report);
    }

    report
        .legacy_monoliths
        .sort_by_key(|a| std::cmp::Reverse(a.prod_loc));
    report
        .soft_loc_warnings
        .sort_by_key(|a| std::cmp::Reverse(a.prod_loc));
    report
        .hard_loc_violations
        .sort_by_key(|a| std::cmp::Reverse(a.prod_loc));
    Ok(report)
}

fn collect_crate_src_files(crates_dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(crates_dir)
        .with_context(|| format!("Failed reading crates dir {}", crates_dir.display()))?;
    for entry in entries.flatten() {
        let src_dir = entry.path().join("src");
        if src_dir.is_dir() {
            collect_rs_recursive(&src_dir, out)?;
        }
    }
    Ok(())
}

fn collect_rs_recursive(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed reading source dir {}", dir.display()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_recursive(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn normalize_rel_path(base: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(base).unwrap_or(path);
    rel.to_string_lossy().replace('\\', "/")
}

pub fn analyze_file_into_report(rel_path: &str, src: &str, report: &mut WorkspaceScanReport) {
    let total_loc = src.lines().count();
    let (stripped, prod_loc) = strip_non_prod_code(src);
    let legacy_loc = is_legacy_over_budget(rel_path);
    if prod_loc > MODULE_HARD_LIMIT_LOC || (legacy_loc && total_loc > MODULE_HARD_LIMIT_LOC) {
        let metric = FileLocMetric {
            rel_path: rel_path.to_string(),
            prod_loc,
            total_loc,
            is_primary_monolith: is_primary_monolith(rel_path),
        };
        if legacy_loc {
            report.legacy_monoliths.push(metric);
        } else {
            report.hard_loc_violations.push(metric);
        }
    } else if prod_loc > MODULE_SOFT_WARN_LOC && !legacy_loc {
        report.soft_loc_warnings.push(FileLocMetric {
            rel_path: rel_path.to_string(),
            prod_loc,
            total_loc,
            is_primary_monolith: false,
        });
    }

    // Zero-panic enforcement applies universally across ALL production files (including legacy LOC files).
    report
        .panic_violations
        .extend(scan_stripped_panics(rel_path, src, &stripped));
}

/// Strips comments, string/raw-string/char literals, and `#[cfg(test)]` items from Rust source,
/// then detects forbidden production panic constructs (`unwrap`, `expect`, `panic!`, `todo!`,
/// `unimplemented!`, `dbg!`) with exact 1-based line numbers.
#[cfg(test)]
pub fn scan_production_panics(rel_path: &str, src: &str) -> Vec<PanicViolation> {
    let (stripped, _) = strip_non_prod_code(src);
    scan_stripped_panics(rel_path, src, &stripped)
}

fn scan_stripped_panics(rel_path: &str, src: &str, stripped: &str) -> Vec<PanicViolation> {
    let raw_lines: Vec<&str> = src.lines().collect();
    let mut violations = Vec::new();

    for (idx, stripped_line) in stripped.lines().enumerate() {
        let line_no = idx + 1;
        let compact = remove_ascii_whitespace(stripped_line);
        for (needle, label) in [
            (".unwrap(", ".unwrap()"),
            (".expect(", ".expect()"),
            ("panic!(", "panic!()"),
            ("todo!(", "todo!()"),
            ("unimplemented!(", "unimplemented!()"),
            ("dbg!(", "dbg!()"),
        ] {
            if contains_token_pattern(&compact, needle) {
                let snippet = raw_lines
                    .get(idx)
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();
                violations.push(PanicViolation {
                    rel_path: rel_path.to_string(),
                    line: line_no,
                    pattern: label,
                    snippet,
                });
            }
        }
    }
    violations
}

fn contains_token_pattern(compact_line: &str, needle: &str) -> bool {
    let bytes = compact_line.as_bytes();
    let mut start = 0usize;
    while let Some(pos) = compact_line[start..].find(needle) {
        let abs = start + pos;
        if needle.starts_with('.') {
            return true;
        }
        // For macro patterns (`panic!(`, `todo!(`, etc.), ensure not part of a longer identifier.
        let prev_is_ident =
            abs > 0 && (bytes[abs - 1].is_ascii_alphanumeric() || bytes[abs - 1] == b'_');
        if !prev_is_ident {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn remove_ascii_whitespace(s: &str) -> String {
    s.chars().filter(|c| !c.is_ascii_whitespace()).collect()
}

/// Replaces comments, literals, and `#[cfg(test)]` items with spaces while preserving
/// exact newline positions so line numbers remain 1:1 with the original source.
/// Also returns the count of non-`#[cfg(test)]` production lines.
fn strip_non_prod_code(src: &str) -> (String, usize) {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let total_lines = src.lines().count();
    let mut test_line_flags = vec![false; total_lines];
    let mut out = vec![b' '; len];
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            out[i] = b'\n';
        }
    }

    let mut i = 0usize;
    let mut line_idx = 0usize;
    let mut pending_cfg_test = false;
    let mut skip_cfg_test_brace_depth: Option<usize> = None;

    let mark_range = |flags: &mut [bool],
                      bytes: &[u8],
                      start: usize,
                      end: usize,
                      cur_line: &mut usize,
                      is_test: bool| {
        for &b in &bytes[start..end.min(bytes.len())] {
            if is_test {
                if let Some(slot) = flags.get_mut(*cur_line) {
                    *slot = true;
                }
            }
            if b == b'\n' {
                *cur_line += 1;
            }
        }
    };

    while i < len {
        let in_test = pending_cfg_test || skip_cfg_test_brace_depth.is_some();

        // 1. Line comment `//...`
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let start = i;
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            mark_range(
                &mut test_line_flags,
                bytes,
                start,
                i,
                &mut line_idx,
                in_test,
            );
            continue;
        }

        // 2. Nested block comment `/* ... */`
        if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            let start = i;
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if i + 1 < len && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if i + 1 < len && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            mark_range(
                &mut test_line_flags,
                bytes,
                start,
                i,
                &mut line_idx,
                in_test,
            );
            continue;
        }

        // 3. Raw string literal `r"..."`, `r#"..."#`, `br#"..."#`
        if let Some(end_idx) = match_raw_string(bytes, i) {
            mark_range(
                &mut test_line_flags,
                bytes,
                i,
                end_idx,
                &mut line_idx,
                in_test,
            );
            i = end_idx;
            continue;
        }

        // 4. Normal or byte string literal `"..."` or `b"..."`
        if bytes[i] == b'"' || (bytes[i] == b'b' && i + 1 < len && bytes[i + 1] == b'"') {
            let end_idx = skip_quoted_string(bytes, if bytes[i] == b'b' { i + 1 } else { i });
            mark_range(
                &mut test_line_flags,
                bytes,
                i,
                end_idx,
                &mut line_idx,
                in_test,
            );
            i = end_idx;
            continue;
        }

        // 5. Char or byte literal `'x'`, `'\''`, `b'x'` (distinguishing lifetimes like `'a`)
        if let Some(end_idx) = match_char_literal(bytes, i) {
            mark_range(
                &mut test_line_flags,
                bytes,
                i,
                end_idx,
                &mut line_idx,
                in_test,
            );
            i = end_idx;
            continue;
        }

        // 6. Currently skipping a `#[cfg(test)]` braced item
        if let Some(depth) = skip_cfg_test_brace_depth {
            if let Some(slot) = test_line_flags.get_mut(line_idx) {
                *slot = true;
            }
            if bytes[i] == b'{' {
                skip_cfg_test_brace_depth = Some(depth + 1);
            } else if bytes[i] == b'}' {
                if depth <= 1 {
                    skip_cfg_test_brace_depth = None;
                } else {
                    skip_cfg_test_brace_depth = Some(depth - 1);
                }
            } else if bytes[i] == b'\n' {
                line_idx += 1;
            }
            i += 1;
            continue;
        }

        // 7. Outer attribute `#[...]`
        if bytes[i] == b'#' && i + 1 < len && bytes[i + 1] == b'[' {
            let attr_end = find_matching_bracket(bytes, i + 1);
            let attr_slice = &src[i..attr_end];
            if is_cfg_test_attribute(attr_slice) {
                pending_cfg_test = true;
                mark_range(
                    &mut test_line_flags,
                    bytes,
                    i,
                    attr_end,
                    &mut line_idx,
                    true,
                );
                i = attr_end;
                continue;
            }
            if pending_cfg_test {
                mark_range(
                    &mut test_line_flags,
                    bytes,
                    i,
                    attr_end,
                    &mut line_idx,
                    true,
                );
                i = attr_end;
                continue;
            }
            copy_slice_preserving_newlines(&mut out, bytes, i, attr_end);
            mark_range(
                &mut test_line_flags,
                bytes,
                i,
                attr_end,
                &mut line_idx,
                false,
            );
            i = attr_end;
            continue;
        }

        // 8. Consuming header of a `#[cfg(test)]` item until its `{` block or `;` terminator.
        if pending_cfg_test {
            if let Some(slot) = test_line_flags.get_mut(line_idx) {
                *slot = true;
            }
            if bytes[i] == b'{' {
                pending_cfg_test = false;
                skip_cfg_test_brace_depth = Some(1);
            } else if bytes[i] == b';' {
                pending_cfg_test = false;
            } else if bytes[i] == b'\n' {
                line_idx += 1;
            }
            i += 1;
            continue;
        }

        // 9. Normal production code byte
        out[i] = bytes[i];
        if bytes[i] == b'\n' {
            line_idx += 1;
        }
        i += 1;
    }

    let test_lines = test_line_flags.into_iter().filter(|&is_t| is_t).count();
    let prod_loc = total_lines.saturating_sub(test_lines);
    (String::from_utf8(out).unwrap_or_default(), prod_loc)
}

fn copy_slice_preserving_newlines(out: &mut [u8], src: &[u8], start: usize, end: usize) {
    let clamped_end = end.min(src.len()).min(out.len());
    if start < clamped_end {
        out[start..clamped_end].copy_from_slice(&src[start..clamped_end]);
    }
}

fn is_cfg_test_attribute(attr: &str) -> bool {
    let compact = remove_ascii_whitespace(attr);
    compact == "#[cfg(test)]"
        || compact.starts_with("#[cfg(all(test,")
        || compact.contains(",test))]")
}

fn find_matching_bracket(bytes: &[u8], open_bracket: usize) -> usize {
    let len = bytes.len();
    let mut i = open_bracket;
    let mut depth = 0usize;
    while i < len {
        if bytes[i] == b'"' {
            i = skip_quoted_string(bytes, i);
            continue;
        }
        if bytes[i] == b'[' {
            depth += 1;
        } else if bytes[i] == b']' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    len
}

fn skip_quoted_string(bytes: &[u8], open_quote: usize) -> usize {
    let len = bytes.len();
    let mut i = open_quote + 1;
    while i < len {
        if bytes[i] == b'\\' {
            i += 2;
        } else if bytes[i] == b'"' {
            return i + 1;
        } else {
            i += 1;
        }
    }
    len
}

fn match_raw_string(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    let mut i = start;
    if bytes[i] == b'b' {
        i += 1;
    }
    if i >= len || bytes[i] != b'r' {
        return None;
    }
    // Ensure `r` is not trailing inside an identifier (e.g. `str"..."` is invalid, `foo_r` is ident).
    if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
        return None;
    }
    i += 1;
    let mut hashes = 0usize;
    while i < len && bytes[i] == b'#' {
        hashes += 1;
        i += 1;
    }
    if i >= len || bytes[i] != b'"' {
        return None;
    }
    i += 1;
    while i < len {
        if bytes[i] == b'"' {
            let mut matched = 0usize;
            while matched < hashes && i + 1 + matched < len && bytes[i + 1 + matched] == b'#' {
                matched += 1;
            }
            if matched == hashes {
                return Some(i + 1 + hashes);
            }
        }
        i += 1;
    }
    Some(len)
}

fn match_char_literal(bytes: &[u8], start: usize) -> Option<usize> {
    let len = bytes.len();
    let mut i = start;
    if bytes[i] == b'b' {
        if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
            return None;
        }
        i += 1;
    }
    if i >= len || bytes[i] != b'\'' {
        return None;
    }
    if i + 2 >= len {
        return None;
    }
    if bytes[i + 1] == b'\\' {
        // Escaped char literal: '\n', '\'', '\x7F', '\u{1F600}'
        let mut j = i + 2;
        let limit = (i + 16).min(len);
        while j < limit {
            if bytes[j] == b'\'' {
                return Some(j + 1);
            }
            if bytes[j] == b'\n' {
                return None;
            }
            j += 1;
        }
        None
    } else if bytes[i + 1] != b'\'' && bytes[i + 1] != b'\n' {
        // Single UTF-8 scalar followed immediately by closing `'`.
        let mut j = i + 1;
        while j < len && (bytes[j] & 0b1100_0000) == 0b1000_0000 {
            j += 1;
        }
        let next = j + 1;
        // Skip remaining continuation bytes if first byte was multibyte lead.
        let mut end_scalar = i + 1;
        if bytes[end_scalar] >= 0x80 {
            end_scalar += 1;
            while end_scalar < len && (bytes[end_scalar] & 0b1100_0000) == 0b1000_0000 {
                end_scalar += 1;
            }
        } else {
            end_scalar = next;
        }
        if end_scalar < len && bytes[end_scalar] == b'\'' {
            Some(end_scalar + 1)
        } else {
            None
        }
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_cfg_test_blocks_comments_and_strings() {
        let src = r##"
// Never call .unwrap() or panic!("boom") in comments!
/* Nested /* .expect("nested") */ todo!() */
pub fn safe_fn<'a>(input: &'a str) -> Option<&'a str> {
    let msg = "do not call .unwrap() or panic!()";
    let raw = r#"raw string with .expect("nope") and dbg!(x)"#;
    let ch = '{';
    let _ = (msg, raw, ch);
    if input.is_empty() { None } else { Some(input) }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn allowed_in_tests() {
        let x = Some(42).unwrap();
        let y = Some(x).expect("ok");
        if y == 0 {
            panic!("never");
        }
        let _ = "brace } inside string";
    }
}
"##;
        let violations = scan_production_panics("aurora-design/src/sample.rs", src);
        assert!(
            violations.is_empty(),
            "unexpected violations: {violations:?}"
        );
    }

    #[test]
    fn detects_production_unwrap_expect_and_panic_with_exact_lines() {
        let src = "\
pub fn bad_one() {
    let _a = Some(1).unwrap();
    let _b = Some(2).expect(\"bad\");
    panic!(\"boom\");
    todo!();
}

#[cfg(test)]
fn helper_in_test() {
    let _ = Some(3).unwrap();
}

pub fn bad_after_test() {
    dbg!(42);
}
";
        let violations = scan_production_panics("aurora-design/src/bad.rs", src);
        let summary: Vec<(usize, &str)> = violations.iter().map(|v| (v.line, v.pattern)).collect();
        assert_eq!(
            summary,
            vec![
                (2, ".unwrap()"),
                (3, ".expect()"),
                (4, "panic!()"),
                (5, "todo!()"),
                (14, "dbg!()"),
            ]
        );
    }

    #[test]
    fn classifies_legacy_monoliths_vs_new_loc_violations() {
        let big_src = "pub fn f() {}\n".repeat(850);
        let medium_src = "pub fn f() {}\n".repeat(550);

        let mut report = WorkspaceScanReport::default();
        analyze_file_into_report("aurora-win32/src/notifications.rs", &big_src, &mut report);
        analyze_file_into_report("aurora-design/src/medium.rs", &medium_src, &mut report);
        assert!(!report.has_failures());
        assert_eq!(report.legacy_monoliths.len(), 1);
        assert_eq!(report.soft_loc_warnings.len(), 1);

        // Decomposed aurora-app/src/main.rs is no longer exempt from the 800-LOC ceiling.
        analyze_file_into_report("aurora-app/src/main.rs", &big_src, &mut report);
        assert!(report.has_failures());
        assert_eq!(report.hard_loc_violations.len(), 1);
        assert_eq!(
            report.hard_loc_violations[0].rel_path,
            "aurora-app/src/main.rs"
        );

        // Thorough inline #[cfg(test)] blocks do not inflate production LOC past 800.
        let mut well_tested = "pub fn f() {}\n".repeat(400);
        well_tested.push_str("#[cfg(test)]\nmod tests {\n");
        well_tested.push_str(&"    fn t() { let _ = Some(1).unwrap(); }\n".repeat(500));
        well_tested.push_str("}\n");
        let mut report2 = WorkspaceScanReport::default();
        analyze_file_into_report(
            "aurora-design/src/well_tested.rs",
            &well_tested,
            &mut report2,
        );
        assert!(!report2.has_failures());
        assert!(report2.soft_loc_warnings.is_empty());

        // Legacy LOC files remain strictly subject to the zero-panic failure gate.
        let legacy_with_panic = "pub fn legacy_bad() { let _ = Some(1).unwrap(); }\n";
        let mut report3 = WorkspaceScanReport::default();
        analyze_file_into_report(
            "aurora-win32/src/notifications.rs",
            legacy_with_panic,
            &mut report3,
        );
        assert!(report3.has_failures());
        assert_eq!(report3.panic_violations.len(), 1);
    }
}
