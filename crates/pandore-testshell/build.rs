//! Builds the reference addons in `addons/` for `wasm32-unknown-unknown`, so
//! that `cargo test` alone runs them (W13). They have their own workspace and
//! lock file, and go to their own target directory under `OUT_DIR`.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let addons = manifest_dir.join("../../addons");
    let target_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("addons");
    println!("cargo:rerun-if-changed={}", addons.display());

    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.arg("build")
        .arg("--manifest-path")
        .arg(addons.join("Cargo.toml"))
        .args([
            "--workspace",
            "--target",
            "wasm32-unknown-unknown",
            "--release",
            "--locked",
        ])
        .arg("--target-dir")
        .arg(&target_dir);
    // The outer build's flags and wrappers (clippy, coverage) are not meant
    // for the addons.
    for var in [
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_MAKEFLAGS",
        "CARGO_PRIMARY_PACKAGE",
    ] {
        cmd.env_remove(var);
    }
    if std::env::var_os("CARGO_NET_OFFLINE").is_some() {
        cmd.arg("--offline");
    }
    let status = cmd.status().expect("run cargo for the addons");
    assert!(status.success(), "building addons/ failed: {status}");
    println!(
        "cargo:rustc-env=PANDORE_ADDONS_WASM_DIR={}",
        target_dir.join("wasm32-unknown-unknown/release").display()
    );
}
