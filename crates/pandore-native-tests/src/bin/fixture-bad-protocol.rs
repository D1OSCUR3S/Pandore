//! Answers the handshake with a protocol the host does not speak.
use pandore_native_sdk::protocol::{read_frame, write_frame};
fn main() {
    let _ = read_frame(&mut std::io::stdin(), 1 << 20);
    let _ = write_frame(
        &mut std::io::stdout(),
        br#"{"type":"hello","protocol":99,"api":"0.1.0"}"#,
    );
    std::thread::sleep(std::time::Duration::from_secs(30));
}
