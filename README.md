# rust-async-tokio

Deterministic static analyzer and agent skill for reviewing async Rust services built with Tokio (`SK042-R01` through `SK042-R07`).

## Install

```sh
cargo install --path .
```

## Usage

CLI execution on a project directory or file:

```sh
rust-async-tokio check src/ --format json --min-severity low
```

Example output (`--format json`):

```json
{
  "findings": [
    {
      "file": "src/lib.rs",
      "line": 2,
      "column": 5,
      "rule_id": "SK042-R01",
      "severity": "high",
      "message": "blocking call `std::thread::sleep` inside async context stalls the Tokio worker thread",
      "suggestion": "Use tokio::time::sleep, tokio::fs, or offload blocking work via tokio::task::spawn_blocking."
    }
  ]
}
```

Library usage:

```rust
use rust_async_tokio::{RuleId, analyze_source};

let src = "pub async fn work() { std::thread::sleep(std::time::Duration::from_secs(1)); }";
let findings = analyze_source("work.rs", src).unwrap();
assert_eq!(findings[0].rule_id, RuleId::R01BlockingInAsync);
```

## Exit codes

| Code | Meaning |
| --- | --- |
| `0` | No findings detected at or above `--min-severity` |
| `1` | One or more findings detected |
| `2` | Usage error, unreadable path, safety limit exceeded, or Rust syntax error |

[Security details](docs/SECURITY.md)
