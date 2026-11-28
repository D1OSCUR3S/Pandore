//! Aborts on the first event.
fn main() {
    pandore_native_sdk::run(|_| std::process::abort());
}
