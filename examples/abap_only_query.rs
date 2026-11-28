//! Example: ABAP-only query with full pushdown
//!
//! This example demonstrates:
//! - Connecting to SAP HANA via ABAP SQL Services
//! - Executing queries with projection, filter, and limit pushdown
//! - Joining multiple ABAP tables with federation (pushed down to HANA)

use datafusion::arrow::util::pretty;
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Configure ABAP SQL connection
    // In a real scenario, you would use proper connection string with credentials
    let connection_string = std::env::var("ABAP_ODBC_CONNECTION_STRING").unwrap_or_else(|_| {
        "Driver={HDBODBC};Host=api.example.com;Port=443;\
             TypeMap=semantic;Client=100;User=USER;Pwd=PASSWORD;\
             ServicePath=/sap/bc/sql/sql1/sap/ZI_VIEW"
            .to_string()
    });

    let config = AbapConnectionConfig::new(connection_string)
        .with_batch_size(10000)
        .with_query_timeout(300);

    println!("Creating ABAP catalog...");
    let catalog = AbapCatalogProvider::try_new(config).await?;

    // Create DataFusion context
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    println!("\n=== Example 1: Simple query with projection and filter pushdown ===");
    let sql = "SELECT CustomerID, CustomerName, Country
               FROM abap.default.ZI_CUSTOMER
               WHERE Country = 'US'
               LIMIT 10";

    println!("SQL: {}", sql);
    let df = ctx.sql(sql).await?;

    // Show the execution plan
    println!("\n--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    // Execute query
    println!("\n--- Results ---");
    df.show_limit(10).await?;

    println!("\n=== Example 2: ABAP-to-ABAP join with pushdown ===");
    let sql = "SELECT c.CustomerID, c.CustomerName, o.OrderID, o.OrderDate
               FROM abap.default.ZI_CUSTOMER c
               JOIN abap.default.ZI_SALESORDER o ON c.CustomerID = o.CustomerID
               WHERE c.Country = 'US' AND o.OrderDate >= DATE '2024-01-01'
               LIMIT 20";

    println!("SQL: {}", sql);
    let df = ctx.sql(sql).await?;

    // Show the execution plan - should show join pushed down to ABAP
    println!("\n--- Execution Plan (note: join should be pushed to ABAP) ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show_limit(20).await?;

    println!("\n=== Example 3: Aggregation with filter pushdown ===");
    let sql = "SELECT Country, COUNT(*) as customer_count, SUM(TotalRevenue) as total_revenue
               FROM abap.default.ZI_CUSTOMER
               WHERE Status = 'ACTIVE'
               GROUP BY Country
               ORDER BY total_revenue DESC
               LIMIT 10";

    println!("SQL: {}", sql);
    let df = ctx.sql(sql).await?;

    println!("\n--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== All queries completed successfully ===");

    Ok(())
}
