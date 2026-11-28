//! For N-T11: tries to read a file the test placed in the home folder and
//! shows what happened. The test signs a copy with the App Sandbox
//! entitlement.
use pandore_native_tests::{text, tree};
fn main() {
    std::process::exit(pandore_native_sdk::run(|event| {
        if event["type"] == "start" {
            let path = std::env::var("HOME").unwrap_or_default() + "/.pandore-sandbox-probe";
            let outcome = match std::fs::read_to_string(&path) {
                Ok(_) => "read-allowed".to_string(),
                Err(e) => format!("read-refused {:?}", e.kind()),
            };
            let _ = pandore_native_sdk::render(&tree(vec![text(&outcome)]));
        }
    }))
}
