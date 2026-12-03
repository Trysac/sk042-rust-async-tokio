pub fn create_queue() {
    let (_tx, _rx) = tokio::sync::mpsc::unbounded_channel::<u64>();
}
