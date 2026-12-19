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
use pallasql_core::{
    storage::Database,
    types::{self, Type, value::Value},
};

use crate::algebra::iu::IURef;

// /// .rlib file in bytes
// const CORE_LIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/core/release/libpallasql_core.rlib"));

/// Type alias for the main function of generated query code. Change as you like.
pub type ExecFunction = fn(
    db: &Database,
    out: &mut (dyn std::io::Write + Send),
) -> Result<(), Box<dyn std::error::Error>>;

#[allow(clippy::type_complexity)]
#[derive(WrapperApi)]
pub struct Api {
    execute: fn(
        db: &Database,
        out: &mut (dyn std::io::Write + Send),
    ) -> Result<(), Box<dyn std::error::Error>>,
}

const PRELUDE: &str = "\
//! This file is auto-generated query code to be compiled and executed by the PallaSQL MMDB

extern crate pallasql_core;
extern crate rayon;

use std::sync::Arc;
use std::sync::Mutex;
use std::io::IoSlice;
use std::cmp::Reverse;

use rayon::prelude::*;

use pallasql_core::types::prelude::*;
use pallasql_core::storage::Database;
use pallasql_core::utils::lazy_hashmap::*;
use pallasql_core::utils::*;
use pallasql_core::zip;

static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[no_mangle]
pub fn execute(db: &Database, mut out: &'static mut (dyn std::io::Write + Send)) -> Result<(), Box<dyn std::error::Error>> {

";

const PRINT_THREAD: &str = "
let (out_send, handle) = spawn_print_thread(out);

";

pub struct Pipeline {
    // Whether each iuref is a reference
    pub produces: Vec<(IURef, bool)>,
}

/// Code generator that builds executable Rust code from relational algebra trees.
///
/// The Codegen struct accumulates generated code fragments from operators using
/// the produce/consume model, then compiles the complete code to a shared library
/// and dynamically loads it for execution.
pub struct Codegen {
    // IURefs that are not references
    pub mat_iurefs: Vec<IURef>,
    // Table declarations
    pub tables: Vec<String>,
    // Column declarations
    pub columns: Vec<(String, usize, types::Type)>,
    // Other declarations
    pub consts: Vec<Value>,
    // Unique number for whatever purpose
    counter: usize,
    pub pre_main: Vec<String>,
    // Main
    pub main: Vec<String>,
    // Directory for generated queries
    pub tempdir: &'static PathBuf,
}

#[allow(clippy::deref_addrof)]
fn tempdir() -> &'static PathBuf {
    static mut TEMPDIR: PathBuf = PathBuf::new();
    static ONCE: Once = Once::new();

    unsafe {
        ONCE.call_once(|| {
            TEMPDIR = match std::env::var_os("pallasql_CODEGEN_DIR").map(PathBuf::from) {
                Some(path) => path,
                None => {
                    let mut td = std::env::temp_dir();
                    td.push(Path::new("pallasql-codegen"));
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
            mat_iurefs: vec![],
            main: Default::default(),
            pre_main: Default::default(),
            tables: Default::default(),
            tempdir: tempdir(),
            consts: vec![],
            counter: 0,
            columns: vec![],
        }
    }
}

impl Codegen {
    pub fn uuid(&mut self) -> usize {
        self.counter += 1;
        self.counter
    }

    pub fn add_table(&mut self, table: &String) {
        if !self.tables.contains(table) {
            self.tables.push(table.clone());
        }
    }

    pub fn add_col(&mut self, table: &String, idx: usize, r#type: Type) {
        if !self.columns.iter().any(|(t, i, _)| t == table && *i == idx) {
            self.columns.push((table.clone(), idx, r#type));
        }
    }

    pub fn add_const(&mut self, value: &Value) {
        if !self.consts.contains(value) {
            self.consts.push(value.clone());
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
    pub fn compile(&self, hash: u64) -> Result<Container<Api>, Box<dyn Error>> {
        // Make sure tempdir exists
        std::fs::create_dir_all(self.tempdir.parent().unwrap())?;
        // In the future we save queries in different files
        let file_path = self.tempdir.with_file_name(format!("file_{}.rs", hash));
        let lib_path = file_path.with_extension("so");

        println!("{}", file_path.display());
        // if !file_path.exists() {
        let mut file = std::fs::File::create(&file_path)?;

        file.write_fmt(format_args!(
            "{PRELUDE}{}\n{}\n{}\n{}\n{PRINT_THREAD}{}\ndrop(out_send);\nhandle.join().unwrap()?;\nOk(())\n}}\n\n",
            self.consts
                .iter()
                .map(|v| format!("let {} = &{};\n", v.const_name(), v.r#gen()))
                .collect::<String>(),
            self.tables
                .iter()
                .map(|t| format!("let table_{t} = db.get_table(\"{t}\")?;\n"))
                .collect::<String>(),
            self.columns
                .iter()
                .map(|(t, i, typ)| format!(
                    "let col_{t}_{i} = table_{t}.cols[{i}].as_{}();\n",
                    typ.type_name()
                ))
                .collect::<String>(),
            self.pre_main.join(""),
            self.main.join(""),
        ))?;
        // }

        // if !lib_path.exists() {
        let status = Command::new("rustc")
            .args([
                OsStr::new("-O"),
                file_path.as_os_str(),
                OsStr::new("-Awarnings"),
                OsStr::new("-o"),
                lib_path.as_os_str(),
                OsStr::new("--extern"),
                OsStr::new(concat!(
                    "pallasql_core=",
                    env!("OUT_DIR"),
                    "/core/release/libpallasql_core.rlib"
                )),
                OsStr::new("-L"),
                OsStr::new(concat!(env!("OUT_DIR"), "/core/release/deps")),
                OsStr::new("-C"),
                OsStr::new("opt-level=3"),
                OsStr::new("--crate-type=dylib"),
            ])
            .status()?;
        if !status.success() {
            Err("Query compilation failed")?
        }
        // }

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
