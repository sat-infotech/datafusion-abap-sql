//! Integration tests requiring a live ABAP SQL connection
//!
//! Set ABAP_ODBC_CONNECTION_STRING environment variable to run these tests:
//! ```bash
//! export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};Host=...;..."
//! cargo test --test integration_tests -- --ignored
//! ```

use datafusion::catalog::CatalogProvider;
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

fn get_test_connection_string() -> Option<String> {
    std::env::var("ABAP_ODBC_CONNECTION_STRING").ok()
}

#[tokio::test]
#[ignore]
async fn test_connection() {
    let connection_string =
        get_test_connection_string().expect("ABAP_ODBC_CONNECTION_STRING not set");

    let config = AbapConnectionConfig::new(connection_string);
    let pool = AbapConnectionPool::try_new(config).unwrap();

    pool.test_connection().await.unwrap();
}

#[tokio::test]
#[ignore]
async fn test_catalog_creation() {
    let connection_string =
        get_test_connection_string().expect("ABAP_ODBC_CONNECTION_STRING not set");

    let config = AbapConnectionConfig::new(connection_string);
    let catalog = AbapCatalogProvider::try_new(config).await.unwrap();

    assert!(!catalog.schema_names().is_empty());
}

#[tokio::test]
#[ignore]
async fn test_simple_query() {
    let connection_string =
        get_test_connection_string().expect("ABAP_ODBC_CONNECTION_STRING not set");

    let config = AbapConnectionConfig::new(connection_string);
    let catalog = AbapCatalogProvider::try_new(config).await.unwrap();

    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    // This assumes a standard SAP table exists
    // Adjust table name for your environment
    let df = ctx
        .sql("SELECT * FROM abap.default.T001 LIMIT 1")
        .await
        .unwrap();

    let results = df.collect().await.unwrap();
    assert!(!results.is_empty());
}

#[tokio::test]
#[ignore]
async fn test_filter_pushdown() {
    let connection_string =
        get_test_connection_string().expect("ABAP_ODBC_CONNECTION_STRING not set");

    let config = AbapConnectionConfig::new(connection_string);
    let catalog = AbapCatalogProvider::try_new(config).await.unwrap();

    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    let df = ctx
        .sql("SELECT * FROM abap.default.T001 WHERE MANDT = '100' LIMIT 10")
        .await
        .unwrap();

    // Check that the plan contains AbapExec
    let plan = df.clone().explain(false, false).unwrap();
    let plan_str = format!("{:?}", plan);
    assert!(plan_str.contains("AbapExec"));

    let results = df.collect().await.unwrap();
    assert!(!results.is_empty());
}
