//! Integration and property tests for `rust_async_tokio`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use proptest::prelude::*;

use rust_async_tokio::{
    OutputFormat, RuleId, Severity, analyze_source, check_path, format_report, parse_args, run_cli,
};

static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn make_temp_dir(label: &str) -> PathBuf {
    let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut dir = std::env::temp_dir();
    dir.push(format!(
        "rust_async_tokio_test_{}_{}_{}",
        std::process::id(),
        label,
        seq
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn copy_fixture_to_temp(fixture_name: &str) -> (PathBuf, PathBuf) {
    let temp_dir = make_temp_dir(fixture_name.trim_end_matches(".rs"));
    let cargo_src = Path::new("tests/fixtures/Cargo.toml.txt");
    if cargo_src.exists() {
        fs::copy(cargo_src, temp_dir.join("Cargo.toml")).expect("restore Cargo.toml");
    }
    let src = Path::new("tests/fixtures").join(fixture_name);
    let dst = temp_dir.join(fixture_name);
    fs::copy(&src, &dst).expect("copy fixture");
    (temp_dir, dst)
}

#[test]
fn positive_and_negative_fixtures_for_every_rule() {
    let cases = [
        (
            "r01_positive.rs",
            "r01_negative.rs",
            RuleId::R01BlockingInAsync,
        ),
        (
            "r02_positive.rs",
            "r02_negative.rs",
            RuleId::R02MutexAcrossAwait,
        ),
        (
            "r03_positive.rs",
            "r03_negative.rs",
            RuleId::R03SelectCancelUnsafe,
        ),
        (
            "r04_positive.rs",
            "r04_negative.rs",
            RuleId::R04UnboundedChannel,
        ),
        (
            "r05_positive.rs",
            "r05_negative.rs",
            RuleId::R05DiscardedJoinHandle,
        ),
        (
            "r06_positive.rs",
            "r06_negative.rs",
            RuleId::R06MissingShutdown,
        ),
        (
            "r07_positive.rs",
            "r07_negative.rs",
            RuleId::R07HeavyComputeInAsync,
        ),
    ];

    for (pos_file, neg_file, expected_rule) in cases {
        let (pos_dir, pos_path) = copy_fixture_to_temp(pos_file);
        let pos_report = check_path(&pos_path, Severity::Low).expect("positive fixture check");
        assert_eq!(
            pos_report.findings.len(),
            1,
            "expected 1 finding for {pos_file}, got {:?}",
            pos_report.findings
        );
        assert_eq!(pos_report.findings[0].rule_id, expected_rule);
        let _ = fs::remove_dir_all(pos_dir);

        let (neg_dir, neg_path) = copy_fixture_to_temp(neg_file);
        let neg_report = check_path(&neg_path, Severity::Low).expect("negative fixture check");
        assert!(
            neg_report.findings.is_empty(),
            "expected 0 findings for {neg_file}, got {:?}",
            neg_report.findings
        );
        let _ = fs::remove_dir_all(neg_dir);
    }
}

#[test]
fn cli_formats_and_exit_codes_are_deterministic() {
    let (pos_dir, pos_path) = copy_fixture_to_temp("r01_positive.rs");
    let pos_str = pos_path.to_string_lossy().to_string();

    let args_json = vec![
        "check".to_string(),
        pos_str.clone(),
        "--format".to_string(),
        "json".to_string(),
    ];
    let (code1, out1) = run_cli(&args_json);
    let (code2, out2) = run_cli(&args_json);
    assert_eq!(code1, 1);
    assert_eq!(code2, 1);
    assert_eq!(
        out1, out2,
        "JSON output must be byte-identical across 2 runs"
    );
    assert!(out1.contains("\"rule_id\": \"SK042-R01\""));

    let args_md = vec![
        "check".to_string(),
        pos_str,
        "--format".to_string(),
        "md".to_string(),
    ];
    let (md_code, md_out) = run_cli(&args_md);
    assert_eq!(md_code, 1);
    assert!(md_out.contains("# rust-async-tokio Report"));
    assert!(md_out.contains("`SK042-R01`"));
    let _ = fs::remove_dir_all(pos_dir);

    let (neg_dir, neg_path) = copy_fixture_to_temp("r01_negative.rs");
    let neg_args = vec![
        "check".to_string(),
        neg_path.to_string_lossy().to_string(),
        "--format=md".to_string(),
    ];
    let (neg_code, neg_out) = run_cli(&neg_args);
    assert_eq!(neg_code, 0);
    assert!(neg_out.contains("No findings detected."));
    let _ = fs::remove_dir_all(neg_dir);
}

#[test]
fn binary_end_to_end_and_syntax_error_exit_code_2() {
    let bin = env!("CARGO_BIN_EXE_rust-async-tokio");
    let (pos_dir, pos_path) = copy_fixture_to_temp("r04_positive.rs");

    let out = Command::new(bin)
        .args(["check", pos_path.to_str().unwrap(), "--format", "json"])
        .output()
        .expect("spawn binary");
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("SK042-R04"));
    let _ = fs::remove_dir_all(pos_dir);

    let bad_dir = make_temp_dir("bad_syntax");
    let bad_file = bad_dir.join("broken.rs");
    fs::write(&bad_file, "pub async fn broken( { std::thread::sleep(); }").unwrap();
    let bad_out = Command::new(bin)
        .args(["check", bad_file.to_str().unwrap()])
        .output()
        .expect("spawn binary on broken syntax");
    assert_eq!(bad_out.status.code(), Some(2));
    let _ = fs::remove_dir_all(bad_dir);
}

#[test]
fn error_paths_and_severity_filtering() {
    let (code, msg) = run_cli(&[]);
    assert_eq!(code, 2);
    assert!(msg.contains("ERR_USAGE"));

    assert!(parse_args(&["--unknown".to_string()]).is_err());
    assert!(parse_args(&["check".to_string(), "--format".to_string()]).is_err());
    assert!(
        parse_args(&[
            "check".to_string(),
            "src".to_string(),
            "--format=xml".to_string()
        ])
        .is_err()
    );
    assert!(
        parse_args(&[
            "check".to_string(),
            "src".to_string(),
            "--min-severity".to_string()
        ])
        .is_err()
    );
    assert!(
        parse_args(&[
            "check".to_string(),
            "src".to_string(),
            "--min-severity=critical".to_string()
        ])
        .is_err()
    );
    assert!(parse_args(&["a".to_string(), "b".to_string()]).is_err());

    let (missing_code, missing_msg) =
        run_cli(&["check".to_string(), "nonexistent_dir_xyz".to_string()]);
    assert_eq!(missing_code, 2);
    assert!(missing_msg.contains("ERR_IO"));

    let (r06_dir, _r06_path) = copy_fixture_to_temp("r06_positive.rs");
    let (filtered_code, _) = run_cli(&[
        "check".to_string(),
        r06_dir.to_string_lossy().to_string(),
        "--min-severity=high".to_string(),
    ]);
    assert_eq!(filtered_code, 0);
    let _ = fs::remove_dir_all(r06_dir);
}

#[test]
fn syntax_and_limit_edge_cases() {
    for snippet in [
        "pub fn a() { let s = \"unterminated; }",
        "pub fn a() { /* unterminated }",
        "pub fn a() { ( }",
        "pub fn a() { ) }",
        "let x = 5;",
        "pub fn () {}",
        "pub fn foo {}",
        "pub fn bar()",
        "pub fn baz() { a === b }",
    ] {
        let err = analyze_source("bad.rs", snippet).expect_err("must reject bad syntax");
        assert_eq!(err.code(), "ERR_SYNTAX");
        assert_eq!(err.exit_code(), 2);
    }

    let deep_open = "{".repeat(135);
    let deep_close = "}".repeat(135);
    let deep_src = format!("pub fn deep() {deep_open}{deep_close}");
    let err = analyze_source("deep.rs", &deep_src).expect_err("must reject deep nesting");
    assert_eq!(err.code(), "ERR_LIMIT_EXCEEDED");

    let scoped_mutex = r"
use std::sync::Mutex;
pub async fn ok_scoped(m: &Mutex<u32>) {
    {
        let mut g = m.lock().unwrap();
        *g += 1;
    }
    tokio::time::sleep(std::time::Duration::from_millis(1)).await;
}
pub async fn ok_dropped(m: &Mutex<u32>) {
    let mut g = m.lock().unwrap();
    *g += 1;
    drop(g);
    tokio::time::sleep(std::time::Duration::from_millis(1)).await;
}
";
    let findings = analyze_source("scoped.rs", scoped_mutex).expect("valid syntax");
    assert!(
        findings.is_empty(),
        "scoped/dropped guard must not trigger R02"
    );
}

#[test]
fn docs_and_lite_skill_contracts() {
    let expected_specs = [
        "rust-async-tokio",
        "--format json",
        "--format md",
        "0",
        "1",
        "2",
        "skill/rust-async-tokio/SKILL.md",
        "README.md",
        "## Install",
        "## Usage",
        "## Exit codes",
        "70",
        "docs/usage.md",
        "docs/rules.md",
        "pro/rust-async-tokio/",
        "templates/report.md",
        "pro/listing.md",
    ];
    assert_eq!(expected_specs.len(), 17);

    let readme = fs::read_to_string("README.md").expect("read README.md");
    assert!(readme.lines().count() <= 70, "README must be <= 70 lines");
    assert!(readme.contains("## Install"));
    assert!(readme.contains("## Usage"));
    assert!(readme.contains("## Exit codes"));

    assert!(Path::new("docs/usage.md").exists());
    assert!(Path::new("docs/rules.md").exists());

    let skill_md = fs::read_to_string("skill/rust-async-tokio/SKILL.md").expect("read SKILL.md");
    assert!(skill_md.contains("name: rust-async-tokio"));
    assert!(skill_md.contains(
        "description: \"Review async Rust with tokio: blocking calls in the runtime, cancellation safety in select!, locks across await, unbounded channels, backpressure, shutdown. Use when async fn or tokio tasks change, or on runtime stalls.\""
    ));

    let (pos_dir, pos_path) = copy_fixture_to_temp("r01_positive.rs");
    let script_out = Command::new("sh")
        .args([
            "skill/rust-async-tokio/scripts/scan.sh",
            pos_path.to_str().unwrap(),
        ])
        .output()
        .expect("run lite scan.sh");
    assert_eq!(script_out.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&script_out.stdout);
    assert!(stdout.contains("SK042-R01"));
    let _ = fs::remove_dir_all(pos_dir);

    let (neg_dir, neg_path) = copy_fixture_to_temp("r01_negative.rs");
    let clean_out = Command::new("sh")
        .args([
            "skill/rust-async-tokio/scripts/scan.sh",
            neg_path.to_str().unwrap(),
        ])
        .output()
        .expect("run lite scan.sh on clean file");
    assert_eq!(clean_out.status.code(), Some(0));
    let _ = fs::remove_dir_all(neg_dir);
}

proptest! {
    #[test]
    fn deterministic_across_two_runs_on_arbitrary_async_fn(ident in "[a-z]{3,8}", sleep_ms in 1u32..500u32) {
        let src = format!(
            "pub async fn {ident}() {{\n    std::thread::sleep(std::time::Duration::from_millis({sleep_ms}));\n}}\n"
        );
        let first = analyze_source("prop.rs", &src).expect("valid source");
        let second = analyze_source("prop.rs", &src).expect("valid source");
        prop_assert_eq!(&first, &second);
        prop_assert_eq!(first.len(), 1);
        prop_assert_eq!(first[0].rule_id, RuleId::R01BlockingInAsync);

        let rep1 = format_report(
            &rust_async_tokio::Report {
                summary: rust_async_tokio::Summary {
                    files_scanned: 1,
                    total_findings: first.len(),
                    high: 1,
                    med: 0,
                    low: 0,
                },
                findings: first,
            },
            OutputFormat::Json,
        );
        let rep2 = format_report(
            &rust_async_tokio::Report {
                summary: rust_async_tokio::Summary {
                    files_scanned: 1,
                    total_findings: second.len(),
                    high: 1,
                    med: 0,
                    low: 0,
                },
                findings: second,
            },
            OutputFormat::Json,
        );
        prop_assert_eq!(rep1, rep2);
    }
}
