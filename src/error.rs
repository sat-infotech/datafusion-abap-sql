//! Error types for DataFusion ABAP SQL integration

use std::fmt;

/// Result type alias for ABAP operations
pub type Result<T> = std::result::Result<T, AbapError>;

/// Errors that can occur when working with ABAP SQL services
#[derive(Debug, thiserror::Error)]
pub enum AbapError {
    /// ODBC-related errors
    #[error("ODBC error: {0}")]
    Odbc(#[from] odbc_api::Error),

    /// Arrow-ODBC errors
    #[error("Arrow ODBC error: {0}")]
    ArrowOdbc(#[from] arrow_odbc::Error),

    /// DataFusion errors
    #[error("DataFusion error: {0}")]
    DataFusion(#[from] datafusion::error::DataFusionError),

    /// Arrow errors
    #[error("Arrow error: {0}")]
    Arrow(#[from] arrow::error::ArrowError),

    /// Connection configuration errors
    #[error("Connection configuration error: {0}")]
    Config(String),

    /// Schema inference errors
    #[error("Schema inference error: {0}")]
    SchemaInference(String),

    /// SQL generation errors
    #[error("SQL generation error: {0}")]
    SqlGeneration(String),

    /// Table not found
    #[error("Table not found: {0}")]
    TableNotFound(String),

    /// Schema not found
    #[error("Schema not found: {0}")]
    SchemaNotFound(String),

    /// Unsupported operation
    #[error("Unsupported operation: {0}")]
    Unsupported(String),

    /// General internal error
    #[error("Internal error: {0}")]
    Internal(String),
}

impl AbapError {
    /// Create a configuration error
    pub fn config(msg: impl Into<String>) -> Self {
        Self::Config(msg.into())
    }

    /// Create a schema inference error
    pub fn schema_inference(msg: impl Into<String>) -> Self {
        Self::SchemaInference(msg.into())
    }

    /// Create a SQL generation error
    pub fn sql_generation(msg: impl Into<String>) -> Self {
        Self::SqlGeneration(msg.into())
    }

    /// Create an internal error
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::Internal(msg.into())
    }

    /// Create an unsupported operation error
    pub fn unsupported(msg: impl Into<String>) -> Self {
        Self::Unsupported(msg.into())
    }
}
