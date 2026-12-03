# Security notes

## Threat model

`rust-async-tokio` is a pure Rust library without dependencies, network access, or runtime file system mutations. 

### Defended
- **Input validation**: The code validates file size (2 MiB limit) and AST delimiter nesting depth (128 limit) to prevent stack overflow or memory exhaustion on malicious inputs.
- **No arbitrary execution**: The analyzer parses source code using lexical analysis and pattern matching. It does not execute the user's code, nor does it spawn external processes or evaluate macros/procedural macros.
- **Path safety**: The analyzer recursively crawls directories but honors standard constraints to avoid deep recursion or cycles.

### Not defended
- **Malicious source code**: Like any static analyzer, this tool operates on untrusted input files. While it prevents memory exhaustion via limits, it does not sandbox the parser environment beyond the operating system's standard protections.
- **External dependencies**: The project is designed for zero-dependency operation in the core logic, minimizing supply chain risk.
