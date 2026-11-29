use std::{
    ffi::OsStr, fmt::Debug, io::Write, path::{Path, PathBuf}, process::Command
};

use dlopen2::wrapper::Container;

use crate::{codegen::Api, statement::Statement};

/// Executes a file
pub enum ExecStatement {
    SourceRust(PathBuf),
    SharedLibrary(PathBuf),
    LoadedSharedLibrary(Container<Api>),
}

impl Debug for ExecStatement {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SourceRust(arg0) => f.debug_tuple("SourceRust").field(arg0).finish(),
            Self::SharedLibrary(arg0) => f.debug_tuple("SharedLibrary").field(arg0).finish(),
            Self::LoadedSharedLibrary(_) => f.debug_tuple("LoadedSharedLibrary").finish(),
        }
    }
}

impl Statement for ExecStatement {
    fn prepare(
        &mut self,
        _db: &mut imlab_core::storage::Database,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if let Self::SourceRust(source) = self {
            let lib_path = source.with_extension("so");
            let status = Command::new("rustc")
                .args([
                    OsStr::new("-O"),
                    source.as_os_str(),
                    OsStr::new("-Awarnings"),
                    OsStr::new("-o"),
                    lib_path.as_os_str(),
                    OsStr::new("--extern"),
                    OsStr::new(concat!(
                        "imlab_core=",
                        env!("OUT_DIR"),
                        "/core/release/libimlab_core.rlib"
                    )),
                    OsStr::new("-L"),
                    OsStr::new(concat!(
                        env!("OUT_DIR"),
                        "/core/release/deps"
                    )),
                    OsStr::new("-C"),
                    OsStr::new("opt-level=3"),
                    OsStr::new("--crate-type=dylib"),
                ])
                .status()?;
            if !status.success() {
                Err("Query compilation failed")?
            }
            *self = Self::SharedLibrary(lib_path)
        }

        if let Self::SharedLibrary(path) = self {
            let cont: Container<Api> = unsafe { Container::load(Path::new(path).canonicalize()?) }?;
            *self = Self::LoadedSharedLibrary(cont)
        }

        Ok(())
    }

    fn execute(
        &mut self,
        db: &mut imlab_core::storage::Database,
        out: &mut (dyn Write + Send),
    ) -> Result<(), Box<dyn std::error::Error>> {
        match self {
            ExecStatement::LoadedSharedLibrary(cont) => cont.execute(db, out)?,
            _ => unreachable!(),
        };

        // PrettyTable::print_rows(&rows, out)?;

        Ok(())
    }
}
