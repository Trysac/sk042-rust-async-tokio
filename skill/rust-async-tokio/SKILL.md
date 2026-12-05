---
name: rust-async-tokio
description: "Review async Rust with tokio: blocking calls in the runtime, cancellation safety in select!, locks across await, unbounded channels, backpressure and shutdown. Use on async fn and tokio tasks."
metadata:
  version: "1.0.0"
---

# rust-async-tokio (Lite Skill)

## When to Use

Activate this skill when reviewing or debugging async Rust code using Tokio, especially when:
- Investigating runtime stalls, high tail latency, or deadlocks under load.
- Inspecting `async fn`, `tokio::spawn`, `tokio::select!`, or `mpsc::unbounded_channel`.
- Checking for `std::thread::sleep`, blocking `std::fs` calls, or `std::sync::MutexGuard` held across `.await`.

## When NOT to use

- Synchronous Rust or async runtimes other than tokio: the rules target tokio.
- Error types and unwrap use: use error-handling-review.
- Concurrency in Go, JVM or C#: use concurrency-review.
- Checking that crate APIs exist with the signatures used: use api-hallucination-check.
- Runtime profiling of a stalled service: use tokio-console or a profiler; this review is static.

## Agent Flow

1. Locate `.rs` source files containing `async fn`, `tokio::spawn`, `select!`, and channel definitions.
2. Run the Lite scanner script on the target path:
   ```sh
   sh skill/rust-async-tokio/scripts/scan.sh <path>
   ```
3. Review each finding against `skill/rust-async-tokio/references/checklist.md`.
4. Propose concrete fixes (`tokio::time::sleep`, `spawn_blocking`, scoped `MutexGuard` drop before `.await`, or bounded `mpsc::channel`).
5. Apply patches and run `cargo check` if permitted by the user.
6. Re-run `sh skill/rust-async-tokio/scripts/scan.sh <path>` to confirm zero findings.

## Exit Codes

- `0`: No findings.
- `1`: One or more findings (`file:line: RULE message`).
- `2`: Usage error, missing path, or syntax error.
