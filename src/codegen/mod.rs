//! Code generation for compiling relational algebra trees to executable Rust code.

use std::{
    error::Error,
    ffi::OsStr,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    sync::Once,
};

use dlopen2::wrapper::{Container, WrapperApi};
use imlab_core::storage::Database;

/// .rlib file in bytes
// const CORE_LIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/core/release/libimlab_core.rlib"));

/// Type alias for the main function of generated query code. Change as you like.
pub type ExecFunction =
    fn(db: &Database, out: &mut dyn std::io::Write) -> Result<(), Box<dyn std::error::Error>>;

#[derive(WrapperApi)]
pub struct Api {
    execute:
        fn(db: &Database, out: &mut dyn std::io::Write) -> Result<(), Box<dyn std::error::Error>>,
}

const PRELUDE: &'static str = "\
//! This file is auto-generated query code to be compiled and executed by the imlab26 MMDB

extern crate imlab_core;

use imlab_core::types::prelude::*;
use imlab_core::storage::Database;
use imlab_core::zip;

#[no_mangle]
pub fn execute(db: &Database, out: &mut dyn std::io::Write) -> Result<(), Box<dyn std::error::Error>> {
";

/// Code generator that builds executable Rust code from relational algebra trees.
///
/// The Codegen struct accumulates generated code fragments from operators using
/// the produce/consume model, then compiles the complete code to a shared library
/// and dynamically loads it for execution.
pub struct Codegen {
    // TODO: Fields to store generated code fragments
    pub frags: Vec<String>,
    // Tables that have been seen
    pub tables: Vec<String>,
    // Directory for generated queries
    pub tempdir: &'static PathBuf,
}

fn tempdir() -> &'static PathBuf {
    static mut TEMPDIR: PathBuf = PathBuf::new();
    static ONCE: Once = Once::new();

    unsafe {
        ONCE.call_once(|| {
            TEMPDIR = match std::env::var_os("IMLAB_CODEGEN_DIR").map(|s| PathBuf::from(s)) {
                Some(path) => path,
                None => {
                    let mut td = std::env::temp_dir();
                    td.push(Path::new("imlab-codegen"));
                    td
                }
            };
            // Makes it easier to use with `Path::with_file_name``
            (&mut *&raw mut TEMPDIR).push("file.rs");
        });

        &*&raw const TEMPDIR
    }
}

impl Default for Codegen {
    fn default() -> Self {
        Self {
            frags: Default::default(),
            tables: Default::default(),
            tempdir: tempdir(),
        }
    }
}

impl Codegen {
    pub fn add_table(&mut self, table: &String) {
        if !self.tables.contains(table) {
            self.tables.push(table.clone());
        }
    }

    /// Compiles the generated code to an executable function.
    ///
    /// Takes the accumulated code fragments, assembles them into a complete
    /// Rust program, compiles it using the Rust compiler, and dynamically
    /// loads the resulting shared library.
    ///
    /// # Returns
    /// * `Ok(MainFunction)` - Dynamically loaded function ready for execution
    /// * `Err(...)` - Compilation or loading error
    pub fn compile(&self) -> Result<Container<Api>, Box<dyn Error>> {
        // Make sure tempdir exists
        std::fs::create_dir_all(self.tempdir.parent().unwrap())?;
        // In the future we save queries in different files
        let file_path = self.tempdir.with_file_name("file.rs");
        let lib_path = file_path.with_extension("so");

        // println!("{file_path:?}");
        let mut file = std::fs::File::create(&file_path)?;

        file.write_fmt(format_args!(
            "{}{}\n{}\nOk(())\n}}\n\n",
            PRELUDE,
            self.tables
                .iter()
                .map(|t| format!("let table_{t} = db.get_table(\"{t}\")?;\n"))
                .collect::<String>(),
            self.frags.join("")
        ))?;

        let status = Command::new("rustc")
            .args([
                OsStr::new("-O"),
                file_path.as_os_str(),
                OsStr::new("-Awarnings"),
                OsStr::new("-o"),
                lib_path.as_os_str(),
                OsStr::new("--extern"),
                OsStr::new(concat!(
                    "imlab_core=",
                    env!("OUT_DIR"),
                    "/core/release/libimlab_core.rlib"
                )),
                OsStr::new("-C"),
                OsStr::new("opt-level=3"),
                OsStr::new("--crate-type=dylib"),
            ])
            .status()?;
        if !status.success() {
            Err("Query compilation failed")?
        }

        Ok(unsafe { Container::load(Path::new(&lib_path).canonicalize()?) }?)
    }

    // TODO: Add methods for code generation
}

#[cfg(test)]
mod tests {
    // use super::*;

    #[test]
    #[ignore] // too expensive for CI
    fn test_codegen() {
        // let mut c = Codegen::default();
        // TODO: Generate some code, compile, execute and assert correctness
    }
}
