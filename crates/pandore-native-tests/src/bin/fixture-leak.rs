//! Allocates and touches memory without end, up to a self-imposed cap of
//! 2 GiB, so the test machine is safe if the OS limit is not enforced.
use pandore_native_tests::{text, tree};
fn main() {
    pandore_native_sdk::run(|_| {
        let _ = pandore_native_sdk::render(&tree(vec![text("leaking")]));
        let mut kept: Vec<Vec<u8>> = Vec::new();
        for _ in 0..32 {
            kept.push(vec![1u8; 64 * 1024 * 1024]);
        }
        let _ = pandore_native_sdk::render(&tree(vec![text(&format!(
            "leak-cap-reached {}",
            kept.len()
        ))]));
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}
