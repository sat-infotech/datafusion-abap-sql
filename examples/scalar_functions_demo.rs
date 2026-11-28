//! Example: Scalar Function Support
//!
//! This example demonstrates scalar function pushdown to SAP HANA.
//!
//! Supported functions:
//! - String: UPPER, LOWER, TRIM, SUBSTRING, CONCAT, LENGTH, etc.
//! - Numeric: ABS, ROUND, CEIL, FLOOR, POWER, SQRT, etc.
//! - Date/Time: CURRENT_DATE, YEAR, MONTH, DAY, EXTRACT, etc.
//! - Conditional: COALESCE, NULLIF, etc.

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

    println!("\n=== Example 1: String Functions ===\n");

    let sql = "SELECT
                   CustomerID,
                   Name,
                   UPPER(Name) as NameUpper,
                   LOWER(Name) as NameLower,
                   TRIM(Name) as NameTrimmed,
                   LENGTH(Name) as NameLength,
                   SUBSTRING(Name, 1, 5) as NameSubstr,
                   CONCAT(CustomerID, '-', Name) as CustomerCode
               FROM abap.default.ZI_CUSTOMER
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: All string functions pushed down to HANA)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 2: Numeric Functions ===\n");

    let sql = "SELECT
                   ProductID,
                   Price,
                   ABS(Price - 100) as PriceDiff,
                   ROUND(Price, 2) as PriceRounded,
                   CEIL(Price) as PriceCeiling,
                   FLOOR(Price) as PriceFloor,
                   SQRT(Price) as PriceSquareRoot,
                   POWER(Price, 2) as PriceSquared
               FROM abap.default.ZI_PRODUCT
               WHERE Price > 0
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 3: Date/Time Functions ===\n");

    let sql = "SELECT
                   OrderID,
                   OrderDate,
                   YEAR(OrderDate) as OrderYear,
                   MONTH(OrderDate) as OrderMonth,
                   DAY(OrderDate) as OrderDay,
                   CURRENT_DATE as Today,
                   CURRENT_TIMESTAMP as Now
               FROM abap.default.ZI_SALESORDER
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 4: Conditional Functions (NULL Handling) ===\n");

    let sql = "SELECT
                   CustomerID,
                   Name,
                   Email,
                   COALESCE(Email, 'no-email@example.com') as EmailOrDefault,
                   NULLIF(Status, '') as StatusClean,
                   COALESCE(TotalRevenue, 0) as RevenueOrZero
               FROM abap.default.ZI_CUSTOMER
               LIMIT 10";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 5: Complex Query with Multiple Functions ===\n");

    let sql = "SELECT
                   UPPER(TRIM(Name)) as CleanName,
                   CONCAT(SUBSTRING(Name, 1, 1), '.', SUBSTRING(Name, LENGTH(Name), 1)) as Initials,
                   ROUND(TotalRevenue / 1000, 2) as RevenueInK,
                   CASE
                       WHEN YEAR(CreatedDate) = YEAR(CURRENT_DATE) THEN 'This Year'
                       WHEN YEAR(CreatedDate) = YEAR(CURRENT_DATE) - 1 THEN 'Last Year'
                       ELSE 'Older'
                   END as YearCategory,
                   COALESCE(Country, 'Unknown') as CountryOrUnknown
               FROM abap.default.ZI_CUSTOMER
               WHERE LENGTH(TRIM(Name)) > 0
                 AND ABS(TotalRevenue) > 0
               ORDER BY TotalRevenue DESC
               LIMIT 20";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: ALL functions pushed down - no local processing needed!)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== Example 6: Functions in WHERE Clause ===\n");

    let sql = "SELECT
                   CustomerID,
                   Name,
                   Email,
                   TotalRevenue
               FROM abap.default.ZI_CUSTOMER
               WHERE UPPER(Status) = 'ACTIVE'
                 AND LENGTH(TRIM(Name)) > 5
                 AND YEAR(CreatedDate) >= 2020
                 AND COALESCE(TotalRevenue, 0) > 1000
               LIMIT 15";

    println!("SQL:\n{}\n", sql);
    let df = ctx.sql(sql).await?;

    println!("--- Execution Plan ---");
    println!("(Note: Functions in WHERE clause are pushed down for filtering)\n");
    let explain_batches = df.clone().explain(false, false)?.collect().await?;
    pretty::print_batches(&explain_batches)?;

    println!("\n--- Results ---");
    df.show().await?;

    println!("\n=== All scalar function examples completed successfully ===");

    println!("\nSupported Function Categories:");
    println!("✓ String Functions: UPPER, LOWER, TRIM, SUBSTRING, CONCAT, LENGTH, REPLACE, etc.");
    println!("✓ Numeric Functions: ABS, ROUND, CEIL, FLOOR, POWER, SQRT, SIGN, MOD, etc.");
    println!("✓ Date/Time Functions: CURRENT_DATE, YEAR, MONTH, DAY, EXTRACT, etc.");
    println!("✓ Conditional Functions: COALESCE, NULLIF, IFNULL");
    println!("✓ Type Conversion: TO_DATE, TO_TIMESTAMP, TO_NUMBER, TO_VARCHAR");

    println!("\nKey Benefits:");
    println!("✓ All functions pushed down to SAP HANA");
    println!("✓ Minimal data transfer (only results)");
    println!("✓ Database-side optimization");
    println!("✓ Consistent with SAP HANA SQL");

    Ok(())
}
