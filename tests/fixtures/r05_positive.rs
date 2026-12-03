pub async fn fire_and_forget() {
    tokio::spawn(async {
        let _ = 1 + 1;
    });
}
