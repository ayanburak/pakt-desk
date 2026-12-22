//! file: crates/client/src/lib.rs
//! importable: yes
//!
//! The desktop window, the later terminal command and the MCP bridge reach the core only through
//! this crate.
//!
//! description: The published contract of the core and the local connection to it.

mod connection;
mod contract;
mod locations;

pub use connection::{Connection, connect, retire, start_and_connect};
pub use contract::*;
pub use locations::{APP_ID, Locations};
