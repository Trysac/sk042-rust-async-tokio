# Project record

## Objective

Review async Rust with tokio: blocking calls in the runtime, cancellation safety in select!, locks across await, unbounded channels, backpressure and shutdown. Use on async fn and tokio tasks.

## Scope

`rust-async-tokio` analyzes Rust source code for common async pitfalls without compiling or executing the code. It implements deterministic rules for blocking calls, mutex usage, cancellation safety, channel capacity, task management, and graceful shutdown. It provides a CLI tool and a library crate.

## Out-of-scope

- Analysis of ownership and lifetimes.
- Performance benchmarking.
- Support for runtimes other than Tokio (e.g., async-std, smol).

## Factory run sk042 (measured from API usage)

| Date (UTC) | Phase | Model | Batch | Input | Output | Cache write | Cache read | Cost (USD) |
|---|---|---|---|---|---|---|---|---|
| 2026-12-03 | generation | google/gemini-4-argon | yes | 7025 | 29047 | 0 | 0 | 0.6090 |
| 2026-12-03 | fix-1 | google/gemini-3.8-flash | no | 354005 | 972 | 0 | 197207 | 0.2839 |
| 2026-12-03 | fix-2 | google/gemini-3.8-flash | no | 116352 | 2804 | 0 | 517453 | 0.1366 |
| 2026-12-03 | fix-3 | google/gemini-3.8-flash | no | 79989 | 557 | 0 | 157287 | 0.0739 |
| 2026-12-03 | audit | google/gemini-3.8-flash | no | 128364 | 818 | 0 | 551594 | 0.1407 |
| 2026-12-03 | docs | google/gemini-3.1-flash-lite | no | 24902 | 1194 | 0 | 0 | 0.0080 |

Total: $1.2522. Prices: vertex line, as measured by its adapter. Providers serve the current version of each model id, so the date tells which version answered; versions, launch stages and price sources per line are in the factory's model register (docs/MODELS.md).
