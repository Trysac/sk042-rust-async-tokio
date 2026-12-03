use tokio::sync::Mutex;

pub async fn update_counter(mu: &Mutex<u64>) {
    let mut guard = mu.lock().await;
    *guard += 1;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
}
