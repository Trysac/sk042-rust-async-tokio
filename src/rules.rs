//! Structural syntax check and rules `SK042-R01` through `SK042-R07`.

use crate::lexer::SanitizedSource;
use crate::{Error, Finding, RuleId};

/// Validates basic Rust item and function header syntax.
///
/// # Errors
///
/// Returns [`Error::Syntax`] if a `fn` declaration lacks an identifier or parameter list, or if
/// invalid top-level tokens are present.
pub fn validate_syntax(file_label: &str, src: &SanitizedSource) -> Result<(), Error> {
    let mut brace_depth = 0usize;
    let mut pending_fn_line: Option<usize> = None;

    for (idx, line) in src.clean_lines.iter().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim();
        if trimmed.contains("===") || trimmed.starts_with(";;") {
            return Err(Error::Syntax {
                file: file_label.to_string(),
                line: line_no,
                detail: "invalid token sequence".to_string(),
            });
        }
        if brace_depth == 0 && trimmed.starts_with("let ") {
            return Err(Error::Syntax {
                file: file_label.to_string(),
                line: line_no,
                detail: "top-level `let` binding is not valid in Rust".to_string(),
            });
        }
        if let Some(after_fn) = find_keyword_after(trimmed, "fn") {
            let rest = after_fn.trim_start();
            let ident: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if ident.is_empty() {
                return Err(Error::Syntax {
                    file: file_label.to_string(),
                    line: line_no,
                    detail: "missing function identifier after `fn`".to_string(),
                });
            }
            let after_ident = rest[ident.len()..].trim_start();
            if !after_ident.starts_with('(') && !after_ident.starts_with('<') {
                return Err(Error::Syntax {
                    file: file_label.to_string(),
                    line: line_no,
                    detail: format!("expected `(` after `fn {ident}`"),
                });
            }
            pending_fn_line = Some(line_no);
        }
        for ch in trimmed.chars() {
            if ch == '{' {
                brace_depth += 1;
                pending_fn_line = None;
            } else if ch == '}' {
                brace_depth = brace_depth.saturating_sub(1);
            } else if ch == ';' && brace_depth == 0 {
                pending_fn_line = None;
            }
        }
    }

    if let Some(line_no) = pending_fn_line {
        return Err(Error::Syntax {
            file: file_label.to_string(),
            line: line_no,
            detail: "function declaration missing body `{ ... }` or `;`".to_string(),
        });
    }
    Ok(())
}

fn find_keyword_after<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let bytes = line.as_bytes();
    let kw_bytes = kw.as_bytes();
    if bytes.len() < kw_bytes.len() {
        return None;
    }
    for i in 0..=(bytes.len() - kw_bytes.len()) {
        if &bytes[i..i + kw_bytes.len()] == kw_bytes {
            let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            let next_idx = i + kw_bytes.len();
            let next_ok = next_idx == bytes.len()
                || !(bytes[next_idx].is_ascii_alphanumeric() || bytes[next_idx] == b'_');
            if prev_ok && next_ok {
                return Some(&line[next_idx..]);
            }
        }
    }
    None
}

/// Runs rules `SK042-R01` through `SK042-R07` on a validated source file.
#[must_use]
pub fn run_all_rules(file_label: &str, src: &SanitizedSource) -> Vec<Finding> {
    let mut findings = Vec::new();
    let async_spans = collect_async_spans(&src.clean_lines);
    check_r01_and_r07(file_label, src, &async_spans, &mut findings);
    check_r02_mutex_across_await(file_label, src, &async_spans, &mut findings);
    check_r03_select_cancellation(file_label, src, &mut findings);
    check_r04_unbounded_channel(file_label, src, &mut findings);
    check_r05_discarded_spawn(file_label, src, &mut findings);
    check_r06_missing_shutdown(file_label, src, &mut findings);
    findings
}

/// Represents a line range `(start_line, end_line)` (1-based, inclusive) of an `async` body.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}

fn collect_async_spans(lines: &[String]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut waiting_async = false;
    let mut active_start: Option<(usize, usize)> = None;
    let mut depth = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if find_keyword_after(line, "async").is_some() && active_start.is_none() {
            waiting_async = true;
        }
        for ch in line.chars() {
            if ch == '{' {
                if waiting_async && active_start.is_none() {
                    active_start = Some((line_no, depth));
                    waiting_async = false;
                }
                depth += 1;
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
                if let Some((start_line, start_depth)) = active_start
                    && depth == start_depth
                {
                    spans.push(Span {
                        start: start_line,
                        end: line_no,
                    });
                    active_start = None;
                }
            }
        }
    }
    spans
}

fn is_in_spans(line_no: usize, spans: &[Span]) -> bool {
    spans.iter().any(|s| line_no >= s.start && line_no <= s.end)
}

fn collect_spawn_blocking_spans(lines: &[String]) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut waiting = false;
    let mut active: Option<(usize, usize)> = None;
    let mut paren_depth = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if line.contains("spawn_blocking") || line.contains("rayon::") {
            waiting = true;
        }
        for ch in line.chars() {
            if ch == '(' {
                if waiting && active.is_none() {
                    active = Some((line_no, paren_depth));
                    waiting = false;
                }
                paren_depth += 1;
            } else if ch == ')' {
                paren_depth = paren_depth.saturating_sub(1);
                if let Some((start_line, start_depth)) = active
                    && paren_depth == start_depth
                {
                    spans.push(Span {
                        start: start_line,
                        end: line_no,
                    });
                    active = None;
                }
            }
        }
    }
    spans
}

fn check_r01_and_r07(
    file_label: &str,
    src: &SanitizedSource,
    async_spans: &[Span],
    findings: &mut Vec<Finding>,
) {
    let blocking_exempt = collect_spawn_blocking_spans(&src.clean_lines);
    let blocking_patterns = [
        ("std::thread::sleep", "std::thread::sleep"),
        ("thread::sleep(", "thread::sleep"),
        ("std::fs::", "std::fs blocking file I/O"),
        ("std::net::", "std::net synchronous socket I/O"),
        ("reqwest::blocking", "reqwest::blocking synchronous client"),
        ("std::io::stdin", "std::io::stdin blocking read"),
    ];
    let heavy_patterns = [
        "bcrypt::hash",
        "argon2::",
        "pbkdf2::",
        "scrypt::",
        "0..1_000_000",
        "0..10_000_000",
        "0..1000000",
    ];

    for (idx, line) in src.clean_lines.iter().enumerate() {
        let line_no = idx + 1;
        if !is_in_spans(line_no, async_spans) || is_in_spans(line_no, &blocking_exempt) {
            continue;
        }
        if line.trim_start().starts_with("use ") {
            continue;
        }
        for (pat, label) in blocking_patterns {
            if let Some(col) = line.find(pat) {
                if pat == "thread::sleep(" && line.contains("std::thread::sleep") {
                    continue;
                }
                findings.push(Finding {
                    file: file_label.to_string(),
                    line: line_no,
                    column: col + 1,
                    rule_id: RuleId::R01BlockingInAsync,
                    severity: RuleId::R01BlockingInAsync.severity(),
                    message: format!(
                        "blocking call `{label}` inside async context stalls the Tokio worker thread"
                    ),
                    suggestion: "Use tokio::time::sleep, tokio::fs, or offload blocking work via tokio::task::spawn_blocking.".to_string(),
                });
                break;
            }
        }
        for pat in heavy_patterns {
            if let Some(col) = line.find(pat) {
                findings.push(Finding {
                    file: file_label.to_string(),
                    line: line_no,
                    column: col + 1,
                    rule_id: RuleId::R07HeavyComputeInAsync,
                    severity: RuleId::R07HeavyComputeInAsync.severity(),
                    message: format!(
                        "CPU-bound computation `{pat}` inside async fn without spawn_blocking or rayon"
                    ),
                    suggestion: "Offload CPU-intensive loops and cryptographic hashing to tokio::task::spawn_blocking or a rayon thread pool.".to_string(),
                });
                break;
            }
        }
    }
}

fn check_r02_mutex_across_await(
    file_label: &str,
    src: &SanitizedSource,
    async_spans: &[Span],
    findings: &mut Vec<Finding>,
) {
    let uses_tokio_mutex = src
        .clean_lines
        .iter()
        .any(|l| l.contains("tokio::sync::Mutex") || l.contains("tokio::sync::RwLock"))
        && !src
            .clean_lines
            .iter()
            .any(|l| l.contains("std::sync::Mutex") || l.contains("std::sync::RwLock"));

    for span in async_spans {
        let mut depth = 0usize;
        let mut active_guards: Vec<(String, usize, usize)> = Vec::new();

        for line_no in span.start..=span.end {
            let line = &src.clean_lines[line_no - 1];
            if let Some(guard_name) = extract_sync_lock_guard(line, uses_tokio_mutex) {
                active_guards.push((guard_name, depth, line_no));
            }
            let active_clone = active_guards.clone();
            for (guard_name, _, _) in &active_clone {
                if line.contains(&format!("drop({guard_name})"))
                    || line.contains(&format!("mem::drop({guard_name})"))
                {
                    active_guards.retain(|(g, _, _)| g != guard_name);
                }
            }
            if let Some(col) = line.find(".await")
                && !line.contains(".lock().await")
                && !line.contains(".read().await")
                && !line.contains(".write().await")
                && let Some((guard_name, _, lock_line)) = active_guards.first()
            {
                findings.push(Finding {
                    file: file_label.to_string(),
                    line: line_no,
                    column: col + 1,
                    rule_id: RuleId::R02MutexAcrossAwait,
                    severity: RuleId::R02MutexAcrossAwait.severity(),
                    message: format!(
                        "std::sync::MutexGuard `{guard_name}` (acquired on line {lock_line}) held across `.await`"
                    ),
                    suggestion: "Drop the std::sync::MutexGuard in a scoped block before .await, or switch to tokio::sync::Mutex if the lock must span .await.".to_string(),
                });
                active_guards.clear();
            }
            for ch in line.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth = depth.saturating_sub(1);
                    active_guards.retain(|(_, g_depth, _)| *g_depth <= depth);
                }
            }
        }
    }
}

fn extract_sync_lock_guard(line: &str, uses_tokio_mutex: bool) -> Option<String> {
    if uses_tokio_mutex || line.contains(".lock().await") {
        return None;
    }
    let is_sync_lock = line.contains(".lock().unwrap()")
        || line.contains(".lock().expect(")
        || line.contains(".lock()?")
        || line.contains("MutexGuard");
    if !is_sync_lock {
        return None;
    }
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("let ")?.trim_start();
    let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
    let ident: String = rest
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    if ident.is_empty() || ident == "_" {
        None
    } else {
        Some(ident)
    }
}

fn check_r03_select_cancellation(
    file_label: &str,
    src: &SanitizedSource,
    findings: &mut Vec<Finding>,
) {
    let unsafe_methods = [
        ".read_exact(",
        ".read_to_end(",
        ".read_to_string(",
        ".write_all(",
        ".flush(",
    ];
    let mut in_select = false;
    let mut select_depth = 0usize;
    let mut depth = 0usize;

    for (idx, line) in src.clean_lines.iter().enumerate() {
        let line_no = idx + 1;
        if line.contains("select!") {
            in_select = true;
            select_depth = depth;
        }
        for ch in line.chars() {
            if ch == '{' {
                depth += 1;
            } else if ch == '}' {
                depth = depth.saturating_sub(1);
                if in_select && depth <= select_depth {
                    in_select = false;
                }
            }
        }
        if in_select {
            for pat in unsafe_methods {
                if let Some(col) = line.find(pat) {
                    let method = pat.trim_matches(|c| c == '.' || c == '(');
                    findings.push(Finding {
                        file: file_label.to_string(),
                        line: line_no,
                        column: col + 1,
                        rule_id: RuleId::R03SelectCancelUnsafe,
                        severity: RuleId::R03SelectCancelUnsafe.severity(),
                        message: format!(
                            "non-cancellation-safe operation `{method}` used inside `select!` branch"
                        ),
                        suggestion: "Avoid non-cancellation-safe methods like read_exact or write_all directly inside select! branches; use read_buf with a persistent buffer or drive the future outside select!.".to_string(),
                    });
                    break;
                }
            }
        }
    }
}

fn check_r04_unbounded_channel(
    file_label: &str,
    src: &SanitizedSource,
    findings: &mut Vec<Finding>,
) {
    for (idx, line) in src.clean_lines.iter().enumerate() {
        let line_no = idx + 1;
        if line.trim_start().starts_with("use ") {
            continue;
        }
        if let Some(col) = line.find("unbounded_channel") {
            findings.push(Finding {
                file: file_label.to_string(),
                line: line_no,
                column: col + 1,
                rule_id: RuleId::R04UnboundedChannel,
                severity: RuleId::R04UnboundedChannel.severity(),
                message: "unbounded channel `unbounded_channel` lacks backpressure and can exhaust memory under load".to_string(),
                suggestion: "Replace mpsc::unbounded_channel() with bounded mpsc::channel(capacity) to enforce backpressure under load.".to_string(),
            });
        }
    }
}

fn check_r05_discarded_spawn(file_label: &str, src: &SanitizedSource, findings: &mut Vec<Finding>) {
    for (idx, line) in src.clean_lines.iter().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim();
        let Some(col) = line.find("tokio::spawn(") else {
            continue;
        };
        let is_let_underscore = trimmed.starts_with("let _ =") || trimmed.starts_with("let _:");
        let is_bare_spawn = trimmed.starts_with("tokio::spawn(")
            && !trimmed.contains(".await")
            && has_semicolon_on_or_after(&src.clean_lines, idx);
        if is_let_underscore || is_bare_spawn {
            findings.push(Finding {
                file: file_label.to_string(),
                line: line_no,
                column: col + 1,
                rule_id: RuleId::R05DiscardedJoinHandle,
                severity: RuleId::R05DiscardedJoinHandle.severity(),
                message: "`tokio::spawn` JoinHandle is discarded without awaiting or supervising errors".to_string(),
                suggestion: "Bind or await the JoinHandle from tokio::spawn, or use tokio::task::JoinSet to track task panics and errors.".to_string(),
            });
        }
    }
}

fn has_semicolon_on_or_after(lines: &[String], start_idx: usize) -> bool {
    let mut paren_depth = 0usize;
    for line in lines.iter().skip(start_idx) {
        for ch in line.chars() {
            if ch == '(' {
                paren_depth += 1;
            } else if ch == ')' {
                paren_depth = paren_depth.saturating_sub(1);
            } else if ch == ';' && paren_depth == 0 {
                return true;
            }
        }
        if paren_depth == 0 {
            break;
        }
    }
    false
}

fn check_r06_missing_shutdown(
    file_label: &str,
    src: &SanitizedSource,
    findings: &mut Vec<Finding>,
) {
    let mut tokio_main_line: Option<usize> = None;
    let mut has_shutdown = false;

    for (idx, line) in src.clean_lines.iter().enumerate() {
        if line.contains("#[tokio::main") && tokio_main_line.is_none() {
            tokio_main_line = Some(idx + 1);
        }
        if line.contains("ctrl_c")
            || line.contains("CancellationToken")
            || line.contains("tokio::signal")
            || line.contains("with_graceful_shutdown")
        {
            has_shutdown = true;
        }
    }

    if let Some(line_no) = tokio_main_line
        && !has_shutdown
    {
        findings.push(Finding {
            file: file_label.to_string(),
            line: line_no,
            column: 1,
            rule_id: RuleId::R06MissingShutdown,
            severity: RuleId::R06MissingShutdown.severity(),
            message: "`#[tokio::main]` service entrypoint lacks graceful shutdown handling (`ctrl_c` or `CancellationToken`)".to_string(),
            suggestion: "Coordinate graceful shutdown using tokio::signal::ctrl_c() or tokio_util::sync::CancellationToken and drain in-flight tasks.".to_string(),
        });
    }
}
