//! Never answers the handshake, like a binary macOS holds before it runs.
fn main() {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
}
