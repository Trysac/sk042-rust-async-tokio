pub async fn poll_endpoint() {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let _ = tokio::task::spawn_blocking(|| {
        std::thread::sleep(std::time::Duration::from_millis(10));
    })
    .await;
}
