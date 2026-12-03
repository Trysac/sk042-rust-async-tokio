pub async fn read_with_timeout(reader: &mut tokio::net::TcpStream, buf: &mut Vec<u8>) {
    tokio::select! {
        _ = reader.read_buf(buf) => {}
        _ = tokio::time::sleep(std::time::Duration::from_secs(1)) => {}
    }
}
