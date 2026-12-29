//! Every call into Windows, except drawing. The rest of the crate stays safe Rust.
pub mod access;
pub mod appbar;
pub mod icons;
pub mod launch;
pub mod monitor;
pub mod popup;
pub mod status;
pub mod taskbar;
pub mod window;
pub mod windows;
