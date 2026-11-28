//! # DataFusion ABAP SQL
//!
//! Production-grade integration of SAP S/4HANA Cloud ABAP SQL Services with Apache DataFusion.
//!
//! This crate enables:
//! - **ABAP-only queries** with full pushdown (projections, filters, limits, joins, aggregations)
//! - **Federated queries** joining ABAP SQL tables with external DataFusion tables
//! - **Aggregate pushdown** for GROUP BY queries (10-100x performance improvement)
//!
//! ## Basic Example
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
//!
//! ## Aggregate Pushdown Example
//!
//! ```no_run
//! use datafusion_abap_sql::{AbapConnectionConfig, AbapCatalogProvider, PushAggregateToAbap};
//! use datafusion::prelude::*;
//! use std::sync::Arc;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = AbapConnectionConfig::new("...".to_string());
//!     let catalog = AbapCatalogProvider::try_new(config).await?;
//!
//!     let ctx = SessionContext::new();
//!
//!     // Enable aggregate pushdown optimization
//!     ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));
//!     ctx.register_catalog("abap", Arc::new(catalog));
//!
//!     // This GROUP BY will be executed on SAP HANA, not locally!
//!     let df = ctx.sql(
//!         "SELECT Country, COUNT(*), SUM(Revenue)
//!          FROM abap.default.ZI_CUSTOMER
//!          GROUP BY Country"
//!     ).await?;
//!
//!     df.show().await?;
//!     Ok(())
//! }
//! ```

pub mod catalog;
pub mod connection;
pub mod error;
pub mod exec;
pub mod federation;
pub mod optimizer;
pub mod schema;
pub mod sql;
pub mod table;

pub use catalog::{AbapCatalogProvider, AbapSchemaProvider};
pub use connection::{AbapConnectionConfig, AbapConnectionPool};
pub use error::{AbapError, Result};
pub use optimizer::{PushAggregateToAbap, PushWindowToAbap};
pub use table::AbapTableProvider;

/// Re-export commonly used types
pub mod prelude {
    pub use crate::catalog::{AbapCatalogProvider, AbapSchemaProvider};
    pub use crate::connection::{AbapConnectionConfig, AbapConnectionPool};
    pub use crate::error::{AbapError, Result};
    pub use crate::optimizer::{PushAggregateToAbap, PushWindowToAbap};
    pub use crate::table::AbapTableProvider;
}
