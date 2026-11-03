//! Database schema and table management.
//!
//! This module provides the core database storage structure.

mod column;
mod database;
mod table;

pub use column::*;
pub use database::*;
pub use table::*;

#[cfg(debug_assertions)]
pub const SEGMENT_SIZE: usize = 8_192;

// Causes stack overflows in debug mode because it's put wholy in the stack
// Should not happen in release
#[cfg(not(debug_assertions))]
pub const SEGMENT_SIZE: usize = 65_536;
