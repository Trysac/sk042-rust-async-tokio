#[tokio::main]
pub async fn main() {
    let _ = tokio::signal::ctrl_c().await;
}
