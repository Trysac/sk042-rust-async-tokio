pub fn create_queue() {
    let (_tx, _rx) = tokio::sync::mpsc::channel::<u64>(256);
}
