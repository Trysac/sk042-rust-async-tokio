#[tokio::main]
pub async fn main() {
    let handle = tokio::spawn(async {});
    let _ = handle.await;
}
