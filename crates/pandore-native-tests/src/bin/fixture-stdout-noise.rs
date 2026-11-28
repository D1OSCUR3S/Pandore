//! Writes plain text to stdout, which belongs to the protocol.
use pandore_native_tests::{text, tree};
fn main() {
    pandore_native_sdk::run(|_| {
        println!("hello from the addon");
        let _ = pandore_native_sdk::render(&tree(vec![text("noisy")]));
    });
}
