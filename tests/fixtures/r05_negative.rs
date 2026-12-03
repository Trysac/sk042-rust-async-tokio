pub async fn supervised_task() {
    let handle = tokio::spawn(async {
        let _ = 1 + 1;
    });
    let _ = handle.await;
}
