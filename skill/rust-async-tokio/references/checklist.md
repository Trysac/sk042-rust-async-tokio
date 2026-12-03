# Tokio Async Review Checklist (Lite)

## SK042-R01 — Blocking Calls in `async fn`

- [ ] Replace `std::thread::sleep` with `tokio::time::sleep(...).await`.
- [ ] Replace `std::fs` synchronous file calls with `tokio::fs` or `tokio::task::spawn_blocking`.
- [ ] Replace `reqwest::blocking` with the async `reqwest::Client`.

## SK042-R02 — `std::sync::MutexGuard` Across `.await`

- [ ] Scope `std::sync::Mutex::lock()` inside a `{ ... }` block that ends before any `.await`.
- [ ] Or call `drop(guard)` explicitly before `.await`.
- [ ] If the lock must be held across `.await`, switch to `tokio::sync::Mutex`.

## SK042-R04 — Unbounded Channels (`mpsc::unbounded_channel`)

- [ ] Replace `tokio::sync::mpsc::unbounded_channel()` with bounded `tokio::sync::mpsc::channel(capacity)`.
- [ ] Ensure producers handle backpressure via `.send(item).await`.
