//! Database Errors that may occur

use std::fmt::Display;

use crate::types::Type;

pub enum Error {
    Parser(ParserError),
    Catalog(CatalogError),
    Internal(InternalError),
    Conversion(ConversionError),
}

impl Error {
    pub fn name(&self) -> &'static str {
        match self {
            Error::Parser(_) => "Parser Error",
            Error::Catalog(_) => "Catalog Error",
            Error::Internal(_) => "Internal Error",
            Error::Conversion(_) => "Conversion Error",
        }
    }
}

pub enum ParserError {}

pub enum CatalogError {
    TableNotExist(String),
    TableExist(String),
    ColumnNotExist(String),
    ColumnExist(String),
}

pub enum InternalError {}

pub struct ConversionError(Type, String, Type);

impl Display for ConversionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Could not convert {} \"{}\" to {}",
            self.0, self.1, self.2
        )
    }
}
