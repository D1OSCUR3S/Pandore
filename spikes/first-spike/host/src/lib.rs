//! Rust host for the first spike: loads one WASM addon package, validates its
//! manifest, runs it on a worker thread and exposes it to Swift through a C ABI.

pub mod ffi;
pub mod manifest;
pub mod runtime;
pub mod strings;
pub mod tree;
pub mod worker;

/// Host API version the spike implements (spec section 2, `api`).
pub const HOST_API: semver::Version = semver::Version::new(1, 0, 0);
