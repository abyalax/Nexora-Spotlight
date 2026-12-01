//! Spotlight core: search model, ranking, IPC wire format and settings.
//!
//! This crate has no UI and no operating-system dependencies, so its tests run on any platform.

pub mod launchpad;
pub mod settings;
pub mod shared;

// Short paths used by the app and platform crates.
pub use launchpad::{categories as appcat, search, spotlight};
pub use shared::{iconmap, iconplate, symbols};
