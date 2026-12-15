//! Pandore shell for Microsoft Windows (docs/design/IDENTITY.md section 9).
//!
//! This part holds the shell's logic and no Win32 call, so it builds and tests
//! on every OS: the spring that moves the shape, the geometry, the hover rules
//! and the palette. The window and the drawing come on top of it.

pub mod blur;
pub mod geometry;
pub mod hover;
pub mod inbox;
pub mod log;
pub mod model;
pub mod palette;
pub mod panel;
pub mod platform;
pub mod spring;

#[cfg(windows)]
pub mod win32;
