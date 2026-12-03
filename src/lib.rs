//! Static analyzer for async Rust with Tokio (`SK042-R01` through `SK042-R07`).
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

pub mod lexer;
pub mod rules;

use std::fmt::{self, Write as _};
use std::fs;
use std::path::{Path, PathBuf};

/// Maximum size in bytes accepted for a single source file (2 MiB).
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

/// Maximum number of source files scanned in a single run.
pub const MAX_FILES: usize = 4096;

/// Maximum delimiter nesting depth permitted when parsing Rust source.
pub const MAX_AST_DEPTH: usize = 128;

/// Crate error type with stable machine-readable error codes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Invalid CLI arguments or flags.
    Usage(String),
    /// File system or I/O failure.
    Io(String),
    /// Rust syntax error detected in the analysed source.
    Syntax {
        /// File path where the syntax error occurred.
        file: String,
        /// 1-based line number.
        line: usize,
        /// Short description of the syntax error.
        detail: String,
    },
    /// Input size, file count, or nesting depth exceeded configured safety limits.
    LimitExceeded(String),
}

impl Error {
    /// Stable machine-readable code for this error.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Usage(_) => "ERR_USAGE",
            Self::Io(_) => "ERR_IO",
            Self::Syntax { .. } => "ERR_SYNTAX",
            Self::LimitExceeded(_) => "ERR_LIMIT_EXCEEDED",
        }
    }

    /// Exit code associated with this error (`2` for all usage, syntax, and limit errors).
    #[must_use]
    pub const fn exit_code(&self) -> i32 {
        2
    }
}

fn truncate_msg(input: &str) -> String {
    let mut out = String::new();
    for (idx, ch) in input.chars().enumerate() {
        if idx >= 180 {
            out.push_str("...");
            break;
        }
        out.push(ch);
    }
    out
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(msg) => write!(f, "[{}] usage error: {}", self.code(), truncate_msg(msg)),
            Self::Io(msg) => write!(f, "[{}] io error: {}", self.code(), truncate_msg(msg)),
            Self::Syntax { file, line, detail } => write!(
                f,
                "[{}] syntax error in {}:{}: {}",
                self.code(),
                truncate_msg(file),
                line,
                truncate_msg(detail)
            ),
            Self::LimitExceeded(msg) => {
                write!(f, "[{}] limit exceeded: {}", self.code(), truncate_msg(msg))
            }
        }
    }
}

impl std::error::Error for Error {}

/// Finding severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Informational / best-practice resilience issue.
    Low,
    /// Medium-severity backpressure, task supervision, or CPU offloading issue.
    Med,
    /// High-severity runtime stall, deadlock, or data-loss hazard.
    High,
}

impl Severity {
    /// Canonical lowercase representation (`low`, `med`, `high`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Med => "med",
            Self::High => "high",
        }
    }

    /// Parses a severity filter string (`low`, `med`, `medium`, `high`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Usage`] if the string is not a recognized severity.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Ok(Self::Low),
            "med" | "medium" => Ok(Self::Med),
            "high" => Ok(Self::High),
            other => Err(Error::Usage(format!(
                "invalid severity '{other}', expected low|med|high"
            ))),
        }
    }
}

/// Supported output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Machine-readable JSON output.
    Json,
    /// Human-readable Markdown report.
    Markdown,
}

impl OutputFormat {
    /// Parses a format flag (`json` or `md`).
    ///
    /// # Errors
    ///
    /// Returns [`Error::Usage`] if the format is not `json` or `md`.
    pub fn parse(raw: &str) -> Result<Self, Error> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "json" => Ok(Self::Json),
            "md" | "markdown" => Ok(Self::Markdown),
            other => Err(Error::Usage(format!(
                "invalid format '{other}', expected json|md"
            ))),
        }
    }
}

/// Rule identifiers implemented by `rust-async-tokio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    /// `SK042-R01`: Blocking call inside `async` context.
    R01BlockingInAsync,
    /// `SK042-R02`: `std::sync::MutexGuard` held across `.await`.
    R02MutexAcrossAwait,
    /// `SK042-R03`: Non-cancellation-safe branch inside `select!`.
    R03SelectCancelUnsafe,
    /// `SK042-R04`: `mpsc::unbounded_channel` usage.
    R04UnboundedChannel,
    /// `SK042-R05`: `tokio::spawn` `JoinHandle` discarded.
    R05DiscardedJoinHandle,
    /// `SK042-R06`: Missing graceful shutdown signal or token.
    R06MissingShutdown,
    /// `SK042-R07`: Heavy CPU computation in `async fn` without `spawn_blocking` or `rayon`.
    R07HeavyComputeInAsync,
}

impl RuleId {
    /// Stable string identifier (`SK042-R01` .. `SK042-R07`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::R01BlockingInAsync => "SK042-R01",
            Self::R02MutexAcrossAwait => "SK042-R02",
            Self::R03SelectCancelUnsafe => "SK042-R03",
            Self::R04UnboundedChannel => "SK042-R04",
            Self::R05DiscardedJoinHandle => "SK042-R05",
            Self::R06MissingShutdown => "SK042-R06",
            Self::R07HeavyComputeInAsync => "SK042-R07",
        }
    }

    /// Default severity for the rule.
    #[must_use]
    pub const fn severity(self) -> Severity {
        match self {
            Self::R01BlockingInAsync | Self::R02MutexAcrossAwait | Self::R03SelectCancelUnsafe => {
                Severity::High
            }
            Self::R04UnboundedChannel
            | Self::R05DiscardedJoinHandle
            | Self::R07HeavyComputeInAsync => Severity::Med,
            Self::R06MissingShutdown => Severity::Low,
        }
    }
}

/// A single diagnostic finding.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// Relative or normalized path to the source file.
    pub file: String,
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub column: usize,
    /// Rule identifier.
    pub rule_id: RuleId,
    /// Finding severity.
    pub severity: Severity,
    /// Diagnostic explanation.
    pub message: String,
    /// Concrete remediation guidance.
    pub suggestion: String,
}

/// Aggregate counts for a scan report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    /// Number of `.rs` files analyzed.
    pub files_scanned: usize,
    /// Total findings matching the severity filter.
    pub total_findings: usize,
    /// Count of `high` findings.
    pub high: usize,
    /// Count of `med` findings.
    pub med: usize,
    /// Count of `low` findings.
    pub low: usize,
}

/// Full deterministic analysis report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Sorted findings.
    pub findings: Vec<Finding>,
    /// Aggregate summary counts.
    pub summary: Summary,
}

/// Configuration for a CLI or library check run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Target file or directory path.
    pub path: PathBuf,
    /// Output format (`json` or `md`).
    pub format: OutputFormat,
    /// Minimum severity threshold.
    pub min_severity: Severity,
}

/// Analyzes a single Rust source string and returns all findings sorted deterministically.
///
/// # Errors
///
/// Returns [`Error::LimitExceeded`] if `source.len() > MAX_FILE_BYTES` or nesting exceeds
/// [`MAX_AST_DEPTH`], or [`Error::Syntax`] if the source is not syntactically valid Rust.
pub fn analyze_source(file_label: &str, source: &str) -> Result<Vec<Finding>, Error> {
    if source.len() > MAX_FILE_BYTES {
        return Err(Error::LimitExceeded(format!(
            "file '{file_label}' size {} exceeds limit {MAX_FILE_BYTES}",
            source.len()
        )));
    }
    let sanitized = lexer::sanitize_and_validate(file_label, source)?;
    rules::validate_syntax(file_label, &sanitized)?;
    let mut findings = rules::run_all_rules(file_label, &sanitized);
    findings.sort();
    Ok(findings)
}

/// Recursively collects `.rs` files from `path` in deterministic lexicographical order.
fn collect_rs_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), Error> {
    if out.len() >= MAX_FILES {
        return Err(Error::LimitExceeded(format!(
            "file count exceeds maximum of {MAX_FILES}"
        )));
    }
    if root.is_file() {
        if root.extension().is_some_and(|ext| ext == "rs") {
            out.push(root.to_path_buf());
        }
        return Ok(());
    }
    let entries = fs::read_dir(root)
        .map_err(|e| Error::Io(format!("cannot read directory '{}': {e}", root.display())))?;
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| Error::Io(format!("directory entry error: {e}")))?;
        paths.push(entry.path());
    }
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if name == "target" || name == ".git" {
            continue;
        }
        if path.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            if out.len() >= MAX_FILES {
                return Err(Error::LimitExceeded(format!(
                    "file count exceeds maximum of {MAX_FILES}"
                )));
            }
            out.push(path);
        }
    }
    Ok(())
}

/// Scans a file or directory path and builds a [`Report`] filtered by `min_severity`.
///
/// # Errors
///
/// Returns [`Error::Io`] if the path does not exist or cannot be read, [`Error::Syntax`] if any
/// scanned `.rs` file contains invalid syntax, or [`Error::LimitExceeded`] when limits are hit.
pub fn check_path(path: &Path, min_severity: Severity) -> Result<Report, Error> {
    if !path.exists() {
        return Err(Error::Io(format!(
            "path '{}' does not exist",
            path.display()
        )));
    }
    let mut files = Vec::new();
    collect_rs_files(path, &mut files)?;
    files.sort();

    let mut findings = Vec::new();
    for file_path in &files {
        let label = file_path.to_string_lossy().replace('\\', "/");
        let content = fs::read_to_string(file_path)
            .map_err(|e| Error::Io(format!("cannot read '{}': {e}", file_path.display())))?;
        let file_findings = analyze_source(&label, &content)?;
        for finding in file_findings {
            if finding.severity >= min_severity {
                findings.push(finding);
            }
        }
    }
    findings.sort();

    let mut high = 0;
    let mut med = 0;
    let mut low = 0;
    for finding in &findings {
        match finding.severity {
            Severity::High => high += 1,
            Severity::Med => med += 1,
            Severity::Low => low += 1,
        }
    }

    Ok(Report {
        summary: Summary {
            files_scanned: files.len(),
            total_findings: findings.len(),
            high,
            med,
            low,
        },
        findings,
    })
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Formats a [`Report`] as deterministic JSON (`--format json`) or Markdown (`--format md`).
#[must_use]
pub fn format_report(report: &Report, format: OutputFormat) -> String {
    match format {
        OutputFormat::Json => {
            let mut out = String::from("{\n  \"findings\": [");
            for (idx, f) in report.findings.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                let _ = write!(
                    out,
                    "\n    {{\n      \"file\": \"{}\",\n      \"line\": {},\n      \"column\": {},\n      \"rule_id\": \"{}\",\n      \"severity\": \"{}\",\n      \"message\": \"{}\",\n      \"suggestion\": \"{}\"\n    }}",
                    json_escape(&f.file),
                    f.line,
                    f.column,
                    f.rule_id.as_str(),
                    f.severity.as_str(),
                    json_escape(&f.message),
                    json_escape(&f.suggestion),
                );
            }
            if !report.findings.is_empty() {
                out.push('\n');
                out.push_str("  ");
            }
            let _ = writeln!(
                out,
                "],\n  \"summary\": {{\n    \"files_scanned\": {},\n    \"total_findings\": {},\n    \"high\": {},\n    \"med\": {},\n    \"low\": {}\n  }}\n}}",
                report.summary.files_scanned,
                report.summary.total_findings,
                report.summary.high,
                report.summary.med,
                report.summary.low,
            );
            out
        }
        OutputFormat::Markdown => {
            let mut out = String::from("# rust-async-tokio Report\n\n");
            let _ = writeln!(out, "- Files scanned: {}", report.summary.files_scanned);
            let _ = writeln!(
                out,
                "- Total findings: {} (high: {}, med: {}, low: {})\n",
                report.summary.total_findings,
                report.summary.high,
                report.summary.med,
                report.summary.low
            );
            if report.findings.is_empty() {
                out.push_str("No findings detected.\n");
            } else {
                out.push_str("| File | Line | Rule | Severity | Message | Suggestion |\n");
                out.push_str("| --- | --- | --- | --- | --- | --- |\n");
                for f in &report.findings {
                    let _ = writeln!(
                        out,
                        "| `{}` | {} | `{}` | `{}` | {} | {} |",
                        f.file,
                        f.line,
                        f.rule_id.as_str(),
                        f.severity.as_str(),
                        f.message,
                        f.suggestion
                    );
                }
            }
            out
        }
    }
}

/// Parses command-line arguments (excluding `argv[0]`).
///
/// Supported syntax:
/// `rust-async-tokio check <path> [--format json|md] [--min-severity low|med|high]`
///
/// # Errors
///
/// Returns [`Error::Usage`] when arguments are missing or invalid.
pub fn parse_args(args: &[String]) -> Result<Config, Error> {
    if args.is_empty() {
        return Err(Error::Usage(
            "usage: rust-async-tokio check <path> [--format json|md] [--min-severity low|med|high]"
                .to_string(),
        ));
    }
    let mut idx = 0;
    if args[0] == "check" {
        idx += 1;
    }
    let mut target_path: Option<PathBuf> = None;
    let mut format = OutputFormat::Json;
    let mut min_severity = Severity::Low;

    while idx < args.len() {
        let arg = &args[idx];
        if arg == "--format" {
            idx += 1;
            let val = args
                .get(idx)
                .ok_or_else(|| Error::Usage("missing value for --format".to_string()))?;
            format = OutputFormat::parse(val)?;
        } else if let Some(val) = arg.strip_prefix("--format=") {
            format = OutputFormat::parse(val)?;
        } else if arg == "--min-severity" {
            idx += 1;
            let val = args
                .get(idx)
                .ok_or_else(|| Error::Usage("missing value for --min-severity".to_string()))?;
            min_severity = Severity::parse(val)?;
        } else if let Some(val) = arg.strip_prefix("--min-severity=") {
            min_severity = Severity::parse(val)?;
        } else if arg.starts_with('-') {
            return Err(Error::Usage(format!("unknown flag '{arg}'")));
        } else if target_path.is_none() {
            target_path = Some(PathBuf::from(arg));
        } else {
            return Err(Error::Usage(format!(
                "unexpected positional argument '{arg}'"
            )));
        }
        idx += 1;
    }

    let path = target_path.ok_or_else(|| Error::Usage("missing <path> argument".to_string()))?;
    Ok(Config {
        path,
        format,
        min_severity,
    })
}

/// Runs the CLI workflow and returns `(exit_code, rendered_output)`.
///
/// Exit codes:
/// - `0`: no findings
/// - `1`: one or more findings
/// - `2`: usage, I/O, limit, or syntax error
#[must_use]
pub fn run_cli(args: &[String]) -> (i32, String) {
    let cfg = match parse_args(args) {
        Ok(c) => c,
        Err(err) => return (err.exit_code(), format!("{err}\n")),
    };
    match check_path(&cfg.path, cfg.min_severity) {
        Ok(report) => {
            let code = i32::from(!report.findings.is_empty());
            let rendered = format_report(&report, cfg.format);
            (code, rendered)
        }
        Err(err) => (err.exit_code(), format!("{err}\n")),
    }
}
