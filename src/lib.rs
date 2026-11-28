//! # DataFusion ABAP SQL
//!
//! Production-grade integration of SAP S/4HANA Cloud ABAP SQL Services with Apache DataFusion.
//!
//! This crate enables:
//! - **ABAP-only queries** with full pushdown (projections, filters, limits, joins, aggregations)
//! - **Federated queries** joining ABAP SQL tables with external DataFusion tables
//!
//! ## Example
//!
//! ```no_run
//! use datafusion_abap_sql::{AbapConnectionConfig, AbapCatalogProvider};
//! use datafusion::prelude::*;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = AbapConnectionConfig::new(
//!         "Driver={HDBODBC};Host=api.example.com;Port=443;TypeMap=semantic;...".to_string()
//!     );
//!
//!     let catalog = AbapCatalogProvider::try_new(config).await?;
//!
//!     let ctx = SessionContext::new();
//!     ctx.register_catalog("abap", std::sync::Arc::new(catalog));
//!
//!     let df = ctx.sql("SELECT * FROM abap.default.ZI_CUSTOMER WHERE Country = 'US'").await?;
//!     df.show().await?;
//!
//!     Ok(())
//! }
//! ```

pub mod catalog;
pub mod connection;
pub mod error;
pub mod exec;
#[cfg(feature = "federation")]
pub mod federation;
pub mod schema;
pub mod sql;
pub mod table;

pub use catalog::{AbapCatalogProvider, AbapSchemaProvider};
pub use connection::{AbapConnectionConfig, AbapConnectionPool};
pub use error::{AbapError, Result};
pub use table::AbapTableProvider;

/// Re-export commonly used types
pub mod prelude {
    pub use crate::catalog::{AbapCatalogProvider, AbapSchemaProvider};
    pub use crate::connection::{AbapConnectionConfig, AbapConnectionPool};
    pub use crate::error::{AbapError, Result};
    pub use crate::table::AbapTableProvider;
}
