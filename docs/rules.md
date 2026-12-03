# Rule Catalog (`SK042-R01` .. `SK042-R07`)

## SK042-R01 — Blocking call in `async fn`

- **Severity**: `high`
- **What**: Detects blocking calls (`std::thread::sleep`, `std::fs::*`, `std::net::*`, `reqwest::blocking`, `std::io::stdin`) inside `async fn` or `async` blocks.
- **Why**: Blocking a Tokio worker thread prevents other tasks scheduled on that worker from making progress and can cause cascading timeouts.
- **Fix**: Replace with `tokio::time::sleep` or `tokio::fs`, or wrap synchronous work inside `tokio::task::spawn_blocking`.
- **Heuristic caveat**: Calls inside `spawn_blocking(...)` closures are excluded; custom wrapper functions around blocking syscalls are not tracked across module boundaries.

## SK042-R02 — `std::sync::MutexGuard` held across `.await`

- **Severity**: `high`
- **What**: Detects a synchronous `std::sync::MutexGuard` that remains live across an `.await` suspension point.
- **Why**: Holding a synchronous lock across `.await` can deadlock the executor when another task on the same worker attempts to lock the same mutex.
- **Fix**: Drop the guard inside an inner `{ ... }` block or via `drop(guard)` before `.await`, or use `tokio::sync::Mutex` if the lock must span `.await`.
- **Heuristic caveat**: Tracks lexical guard bindings and `drop(guard)` within the enclosing async block.

## SK042-R03 — Non-cancellation-safe branch in `select!`

- **Severity**: `high`
- **What**: Detects `.read_exact(`, `.read_to_end(`, `.read_to_string(`, `.write_all(`, or `.flush(` inside a `tokio::select!` branch.
- **Why**: When another `select!` branch completes first, the losing future is dropped mid-operation, discarding partially read or written bytes.
- **Fix**: Use `AsyncReadExt::read_buf` with a persistent buffer or pin the future outside the `select!` loop.
- **Heuristic caveat**: Flags direct method calls inside `select!` blocks.

## SK042-R04 — Unbounded channel (`mpsc::unbounded_channel`)

- **Severity**: `med`
- **What**: Detects `mpsc::unbounded_channel` creation.
- **Why**: Unbounded queues remove producer backpressure and allow memory usage to grow without bound when consumers fall behind.
- **Fix**: Use bounded `tokio::sync::mpsc::channel(capacity)` and handle backpressure.
- **Heuristic caveat**: Intentional low-volume control channels may still trigger this warning.

## SK042-R05 — Discarded `tokio::spawn` `JoinHandle`

- **Severity**: `med`
- **What**: Detects `tokio::spawn(...)` statements whose `JoinHandle` is dropped (`tokio::spawn(...);` or `let _ = tokio::spawn(...);`).
- **Why**: Detached tasks silently swallow panics and errors and cannot be awaited during shutdown.
- **Fix**: Await or store the `JoinHandle`, or manage tasks in a `tokio::task::JoinSet`.
- **Heuristic caveat**: Tasks supervised via internal channels rather than `JoinHandle` still trigger if the handle is discarded.

## SK042-R06 — Missing graceful shutdown handling

- **Severity**: `low`
- **What**: Detects `#[tokio::main]` entrypoints that do not reference `ctrl_c`, `tokio::signal`, `CancellationToken`, or `with_graceful_shutdown`.
- **Why**: Abrupt process termination drops in-flight requests and buffered writes.
- **Fix**: Listen for `tokio::signal::ctrl_c()` or propagate a `CancellationToken` to background tasks.
- **Heuristic caveat**: Checks the file containing `#[tokio::main]`; shutdown logic delegated to another module may not be visible in a single-file check.

## SK042-R07 — Heavy CPU computation in `async fn`

- **Severity**: `med`
- **What**: Detects CPU-heavy hashing (`bcrypt::hash`, `argon2::`, `pbkdf2::`, `scrypt::`) or large tight loops (`0..1_000_000`) inside `async fn` without `spawn_blocking` or `rayon`.
- **Why**: Long uninterrupted CPU bursts starve sibling tasks on the cooperative Tokio scheduler.
- **Fix**: Offload CPU-bound work to `tokio::task::spawn_blocking` or `rayon`.
- **Heuristic caveat**: Matches known heavy patterns and large literal loop bounds.
