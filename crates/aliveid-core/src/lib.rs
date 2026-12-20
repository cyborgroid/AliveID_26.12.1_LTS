//! AliveID OS core: hardware integration for the one supported device,
//! the Lenovo Legion Pro 5 16IAX10H.
//!
//! AliveID = Alive Identity.

pub mod config;
pub mod display;
pub mod doctor;
pub mod games;
pub mod hw;
pub mod notify;
pub mod nvidia;
pub mod power;
pub mod privileged;
pub mod status;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
