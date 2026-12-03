# Architecture

## Overview

`rust-async-tokio` is structured into three layers:

1. **Lexical Sanitizer (`src/lexer.rs`)**: Strips line and nested block comments, masks string and character literals while preserving 1-based line numbers, and verifies balanced delimiters up to `MAX_AST_DEPTH` (128).
2. **Syntax & Rule Engine (`src/rules.rs`)**: Validates function declarations and item structure, identifies `async` and `spawn_blocking` lexical spans, and executes rules `SK042-R01` through `SK042-R07`.
3. **Deterministic Reporter & CLI (`src/lib.rs`, `src/bin/rust-async-tokio.rs`)**: Walks directories in sorted order, filters findings by `--min-severity`, and formats reports in JSON (`--format json`) or Markdown (`--format md`).
