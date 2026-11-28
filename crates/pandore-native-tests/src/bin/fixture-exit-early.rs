//! Renders on start, then exits with 0 before answering.
use pandore_native_tests::{text, tree};
fn main() {
    pandore_native_sdk::run(|_| {
        let _ = pandore_native_sdk::render(&tree(vec![text("leaving")]));
        std::process::exit(0);
    });
}
