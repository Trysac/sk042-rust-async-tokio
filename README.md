# rust-async-tokio

Deterministic static analyzer and agent skill for reviewing async Rust services built with Tokio (`SK042-R01` through `SK042-R07`).

## Install

```sh
cargo install --path .
```

## Use it in an agent

The skill is the folder `skill/rust-async-tokio/`. Copy it to where your agent looks for skills; for Claude Code:

```sh
git clone --depth 1 https://github.com/Trysac/sk042-rust-async-tokio.git
mkdir -p ~/.claude/skills
cp -r sk042-rust-async-tokio/skill/rust-async-tokio ~/.claude/skills/
```

Start a new session and ask for the task ("Review the tokio tasks in this service.") or call it by name: `/rust-async-tokio`.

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
