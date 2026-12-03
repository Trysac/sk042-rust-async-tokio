# Usage Guide

`rust-async-tokio` inspects `.rs` source files for Tokio runtime hazards without executing the analysed code, accessing the network, or reading environment variables.

## Command Syntax

```sh
rust-async-tokio check <path> [--format json|md] [--min-severity low|med|high]
```

### Arguments and Flags

- `<path>`: Path to a `.rs` file or project directory. Directories are walked recursively in lexicographical order, skipping `target` and `.git`.
- `--format json|md`: Output format. Defaults to `json`.
- `--min-severity low|med|high`: Filters out findings below the specified level. Defaults to `low`.

## Exit Codes

- `0`: Scan completed with zero findings.
- `1`: Scan completed with one or more findings matching the severity filter.
- `2`: Usage error (unknown flag, invalid format/severity, missing path), file I/O error, safety limit exceeded, or syntax error in a scanned `.rs` file.

## Lite Skill Scripts

To run the dependency-free POSIX shell scanner (covering `SK042-R01`, `SK042-R02`, and `SK042-R04`) without compiling the Rust CLI:

```sh
sh skill/rust-async-tokio/scripts/scan.sh <path>
```
