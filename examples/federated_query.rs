//! Example: Federated queries joining ABAP with external data sources
//!
//! This example demonstrates:
//! - Registering ABAP catalog alongside Parquet/Iceberg tables
//! - Running ABAP-only joins (pushed down to HANA)
//! - Running federated joins between ABAP and local data (in-memory HashJoin)
//! - Verifying pushdown via EXPLAIN plans

use datafusion::arrow::array::{Int32Array, StringArray};
use datafusion::arrow::datatypes::{DataType, Field, Schema};
use datafusion::arrow::record_batch::RecordBatch;
use datafusion::arrow::util::pretty;
use datafusion::datasource::MemTable;
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Configure ABAP SQL connection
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

    // Create a local in-memory table to simulate Parquet/Iceberg data
    println!("Creating local enrichment table...");
    let local_schema = Arc::new(Schema::new(vec![
        Field::new("customer_id", DataType::Int32, false),
        Field::new("segment", DataType::Utf8, false),
        Field::new("lifetime_value", DataType::Int32, false),
    ]));

    let local_data = RecordBatch::try_new(
        local_schema.clone(),
        vec![
            Arc::new(Int32Array::from(vec![1001, 1002, 1003, 1004, 1005])),
            Arc::new(StringArray::from(vec![
                "Premium", "Standard", "Premium", "Standard", "VIP",
            ])),
            Arc::new(Int32Array::from(vec![50000, 25000, 75000, 30000, 100000])),
        ],
    )?;

    let local_table = MemTable::try_new(local_schema, vec![vec![local_data]])?;
    ctx.register_table("customer_segments", Arc::new(local_table))?;

    println!("\n========================================");
    println!("=== Example 1: ABAP-only join (pushed down to HANA) ===");
    println!("========================================\n");

    let sql = "SELECT c.CustomerID, c.CustomerName, c.Country, o.OrderID, o.OrderDate
               FROM abap.default.ZI_CUSTOMER c
               JOIN abap.default.ZI_SALESORDER o ON c.CustomerID = o.CustomerID
               WHERE c.Country = 'DE'
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    // Show the execution plan - join should be pushed to ABAP
    println!("--- Logical Plan ---");
    println!("{}\n", df.logical_plan());

    println!("--- Execution Plan ---");
    println!("(Note: The join between ZI_CUSTOMER and ZI_SALESORDER should be executed");
    println!(" as a single AbapExec node, indicating full pushdown to SAP HANA)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;
    println!();

    println!("--- Sample Results ---");
    df.show_limit(5).await?;

    println!("\n========================================");
    println!("=== Example 2: Federated join (ABAP + local data) ===");
    println!("========================================\n");

    let sql = "SELECT
                   c.CustomerID,
                   c.CustomerName,
                   c.Country,
                   s.segment,
                   s.lifetime_value
               FROM abap.default.ZI_CUSTOMER c
               JOIN customer_segments s ON c.CustomerID = s.customer_id
               WHERE c.Country IN ('US', 'DE')
               ORDER BY s.lifetime_value DESC
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Logical Plan ---");
    println!("{}\n", df.logical_plan());

    println!("--- Execution Plan ---");
    println!("(Note: The ABAP side filter (Country IN ('US', 'DE')) should be pushed down,");
    println!(" but the join itself should be a HashJoin executed in DataFusion)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;
    println!();

    println!("--- Sample Results ---");
    df.show_limit(5).await?;

    println!("\n========================================");
    println!("=== Example 3: Complex federated aggregation ===");
    println!("========================================\n");

    let sql = "SELECT
                   s.segment,
                   c.Country,
                   COUNT(*) as customer_count,
                   AVG(s.lifetime_value) as avg_lifetime_value,
                   SUM(s.lifetime_value) as total_lifetime_value
               FROM abap.default.ZI_CUSTOMER c
               JOIN customer_segments s ON c.CustomerID = s.customer_id
               GROUP BY s.segment, c.Country
               ORDER BY total_lifetime_value DESC";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: Filter pushdown to ABAP, in-memory join and aggregation)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;
    println!();

    println!("--- Results ---");
    df.show().await?;

    println!("\n========================================");
    println!("=== Example 4: Multiple ABAP tables + external ===");
    println!("========================================\n");

    let sql = "SELECT
                   c.CustomerName,
                   c.Country,
                   o.OrderID,
                   o.OrderDate,
                   s.segment,
                   s.lifetime_value
               FROM abap.default.ZI_CUSTOMER c
               JOIN abap.default.ZI_SALESORDER o ON c.CustomerID = o.CustomerID
               JOIN customer_segments s ON c.CustomerID = s.customer_id
               WHERE c.Country = 'US'
                 AND o.OrderDate >= DATE '2024-01-01'
                 AND s.segment = 'Premium'
               ORDER BY o.OrderDate DESC
               LIMIT 20";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: ZI_CUSTOMER <-> ZI_SALESORDER join should be pushed to ABAP,");
    println!(" then joined in-memory with customer_segments)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;
    println!();

    println!("--- Sample Results ---");
    df.show_limit(10).await?;

    println!("\n========================================");
    println!("=== All federated queries completed successfully ===");
    println!("========================================\n");

    println!("Key observations:");
    println!("1. ABAP-to-ABAP joins are executed as a single query on SAP HANA");
    println!("2. ABAP filters are always pushed down for maximum efficiency");
    println!("3. Cross-source joins use in-memory HashJoin after fetching filtered data");
    println!("4. The federation layer transparently optimizes query execution");

    Ok(())
}
