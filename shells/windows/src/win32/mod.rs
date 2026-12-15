//! Everything that calls Win32, Direct2D or DirectWrite. The logic it uses
//! lives in the modules next to this one and tests on every OS.

pub mod render;
pub mod system;
pub mod window;
