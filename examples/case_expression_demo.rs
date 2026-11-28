//! Example: CASE expression support
//!
//! This example demonstrates the use of CASE expressions with full pushdown to SAP HANA.
//!
//! CASE expressions allow conditional logic in queries:
//! - Simple CASE: CASE column WHEN value1 THEN result1 WHEN value2 THEN result2 ELSE default END
//! - Searched CASE: CASE WHEN condition1 THEN result1 WHEN condition2 THEN result2 ELSE default END

use datafusion::arrow::util::pretty;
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

    let config = AbapConnectionConfig::new(connection_string);
    let catalog = AbapCatalogProvider::try_new(config).await?;

    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    println!("\n=== Example 1: Simple CASE with Status Categorization ===\n");

    // Searched CASE: Categorize customers based on status
    let sql = "SELECT
                   CustomerID,
                   Name,
                   Status,
                   CASE
                       WHEN Status = 'ACTIVE' THEN 'A'
                       WHEN Status = 'INACTIVE' THEN 'I'
                       WHEN Status = 'PENDING' THEN 'P'
                       ELSE 'U'
                   END as StatusCode
               FROM abap.default.ZI_CUSTOMER
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: CASE expression should be pushed down to ABAP)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 2: Price Tier Classification ===\n");

    // Multiple WHEN conditions with numeric comparisons
    let sql = "SELECT
                   ProductID,
                   ProductName,
                   Price,
                   CASE
                       WHEN Price > 1000 THEN 'Premium'
                       WHEN Price > 500 THEN 'Standard'
                       WHEN Price > 100 THEN 'Economy'
                       ELSE 'Budget'
                   END as PriceTier
               FROM abap.default.ZI_PRODUCT
               WHERE Price IS NOT NULL
               ORDER BY Price DESC
               LIMIT 20";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 3: Complex Conditions with AND/OR ===\n");

    // CASE with complex boolean logic
    let sql = "SELECT
                   CustomerID,
                   Name,
                   Status,
                   TotalRevenue,
                   CASE
                       WHEN Status = 'ACTIVE' AND TotalRevenue > 100000 THEN 'Premium Active'
                       WHEN Status = 'ACTIVE' AND TotalRevenue > 10000 THEN 'Standard Active'
                       WHEN Status = 'ACTIVE' OR Status = 'PENDING' THEN 'Regular'
                       ELSE 'Other'
                   END as CustomerSegment
               FROM abap.default.ZI_CUSTOMER
               WHERE TotalRevenue IS NOT NULL
               ORDER BY TotalRevenue DESC
               LIMIT 15";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 4: CASE in WHERE Clause ===\n");

    // Using CASE expression in WHERE clause for filtering
    let sql = "SELECT
                   OrderID,
                   CustomerID,
                   OrderStatus,
                   TotalAmount
               FROM abap.default.ZI_SALESORDER
               WHERE CASE
                       WHEN OrderStatus = 'COMPLETED' THEN TotalAmount > 1000
                       WHEN OrderStatus = 'PENDING' THEN TotalAmount > 500
                       ELSE FALSE
                     END
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 5: Nested CASE Expressions ===\n");

    // CASE within CASE for complex categorization
    let sql = "SELECT
                   CustomerID,
                   Name,
                   Country,
                   Status,
                   CASE
                       WHEN Country IN ('US', 'CA', 'MX') THEN
                           CASE
                               WHEN Status = 'ACTIVE' THEN 'NA-Active'
                               ELSE 'NA-Other'
                           END
                       WHEN Country IN ('DE', 'FR', 'GB') THEN
                           CASE
                               WHEN Status = 'ACTIVE' THEN 'EU-Active'
                               ELSE 'EU-Other'
                           END
                       ELSE 'ROW'
                   END as RegionStatus
               FROM abap.default.ZI_CUSTOMER
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== All CASE expression examples completed successfully ===");
    println!("\nKey Benefits:");
    println!("✓ CASE expressions are pushed down to SAP HANA");
    println!("✓ Conditional logic executed in the database");
    println!("✓ Reduced data transfer (only results returned)");
    println!("✓ Full support for nested and complex conditions");

    Ok(())
}
