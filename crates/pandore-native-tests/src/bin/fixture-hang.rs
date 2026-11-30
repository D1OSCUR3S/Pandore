//! Renders, then never finishes handling start.
use pandore_native_tests::{text, tree};
fn main() {
    pandore_native_sdk::run(|_| {
        let _ = pandore_native_sdk::render(&tree(vec![text("hanging")]));
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
        }
    });
}
