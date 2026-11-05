//! Code generation for compiling relational algebra trees to executable Rust code.

use std::error::Error;

use dlopen2::wrapper::WrapperApi;
use imlab_core::storage::Database;

/// .rlib file in bytes
// const CORE_LIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/core/release/libimlab_core.rlib"));

/// Type alias for the main function of generated query code. Change as you like.
type MainFunction = fn(db: &Database) -> Result<Vec<Vec<String>>, Box<dyn Error>>;

#[derive(WrapperApi)]
pub struct Api {
    execute: fn(db: &Database) -> Result<Vec<Vec<String>>, Box<dyn Error>>,
}

const PRELUDE: &'static str = "\
//! This file is auto-generated query code to be compiled and executed by the imlab26 MMDB

extern crate imlab_core;

use imlab_core::types::prelude::*;
use imlab_core::types::{Type, TypeTrait};
use imlab_core::storage::Database;

";

/// Code generator that builds executable Rust code from relational algebra trees.
///
/// The Codegen struct accumulates generated code fragments from operators using
/// the produce/consume model, then compiles the complete code to a shared library
/// and dynamically loads it for execution.
#[derive(Default)]
pub struct Codegen {
    // TODO: Fields to store generated code fragments
    pub frags: Vec<String>
}

impl Codegen {
    /// Compiles the generated code to an executable function.
    ///
    /// Takes the accumulated code fragments, assembles them into a complete
    /// Rust program, compiles it using the Rust compiler, and dynamically
    /// loads the resulting shared library.
    ///
    /// # Returns
    /// * `Ok(MainFunction)` - Dynamically loaded function ready for execution
    /// * `Err(...)` - Compilation or loading error
    pub fn compile(&self) -> Result<MainFunction, Box<dyn Error>> {
        todo!()
    }

    // TODO: Add methods for code generation
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore] // too expensive for CI
    fn test_codegen() {
        let mut c = Codegen::default();
        // TODO: Generate some code, compile, execute and assert correctness
    }
}
