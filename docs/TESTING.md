# Testing

## Coverage

- `tests/api.rs`: Integration tests using fixtures in `tests/fixtures/`. These tests exercise the full analysis pipeline, ensuring `analyze_source` returns the expected rules and reports correctly.
- Positive/Negative fixtures: For every rule (SK042-R01 to R07), the test suite verifies a positive case (finding reported) and a negative case (no finding).
- Edge cases: Tests in `tests/api.rs` cover syntax errors (exit 2) and nesting depth limits (ERR_LIMIT_EXCEEDED).
- Property tests: Using `proptest` to ensure deterministic output for arbitrary async function structures.
- CLI tests: Verifying that `run_cli` returns the correct exit codes (0, 1, 2) and formats output correctly.

## Determinism

All tests are designed to be deterministic: they do not rely on wall-clock time, do not open network connections, and do not read environment variables that influence internal logic.