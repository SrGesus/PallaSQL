use std::{fmt::Debug, mem, path::Path, process::Command};

use dlopen2::wrapper::Container;

use crate::{codegen::Api, statement::Statement};

/// Executes a file
pub enum ExecStatement {
    SourceRust(String),
    SharedLibrary(String),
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
            Command::new("rustc")
                .args([
                    "-O",
                    source,
                    "--extern",
                    concat!("imlab_core=", env!("OUT_DIR"), "/core/release/libimlab_core.rlib"),
                    "-C",
                    "opt-level=3",
                    "--crate-type=dylib",
                ])
                .status()?;
            source.replace_range(source.len()-2.., "so");
            source.insert_str(source.rfind('/').unwrap_or(0), "lib");
            *self = Self::SharedLibrary(mem::take(source))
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
        _out: &mut dyn std::io::Write,
    ) -> Result<(), Box<dyn std::error::Error>> {

        match self {
            ExecStatement::LoadedSharedLibrary(cont) => {
                cont.execute(&db)?;
            },
            _ => unreachable!(),
        }

        Ok(())
    }
}
