# Pure-std lexical and structural Rust analyzer for Tokio async hazards

Status: accepted (generated, pending human review)

## Context

The `rust-async-tokio` tool must deterministically detect seven Tokio async anti-patterns (`SK042-R01` through `SK042-R07`), reject invalid Rust syntax with exit code 2, and operate offline without external runtime dependencies.

## Decision

Implement a two-stage pure-`std` analyzer: `lexer::sanitize_and_validate` strips comments and string literals while enforcing delimiter balance and `MAX_AST_DEPTH`, followed by `rules::run_all_rules` which tracks `async` and `spawn_blocking` scopes, `std::sync::MutexGuard` lifetimes across `.await`, `select!` branches, channel constructors, `tokio::spawn` handles, and graceful shutdown signals.

## Consequences

The crate compiles with zero external dependencies, produces byte-identical JSON and Markdown reports across runs, and enforces strict safety bounds on file size, file count, and AST depth.
