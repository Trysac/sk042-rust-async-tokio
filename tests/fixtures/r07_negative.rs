pub async fn compute_digest() -> u64 {
    tokio::task::spawn_blocking(|| {
        let mut acc = 0u64;
        for i in 0..1_000_000 {
            acc = acc.wrapping_add(i);
        }
        acc
    })
    .await
    .unwrap_or(0)
}
