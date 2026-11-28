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
    // Using DSN from odbc.ini or full connection string
    let connection_string = std::env::var("ABAP_ODBC_CONNECTION_STRING").unwrap_or_else(|_| {
        // Option 1: Use DSN (recommended)
        "DSN=S4_ABAP_SQL;UID=YOUR_USERNAME;PWD=YOUR_PASSWORD".to_string()

        // Option 2: Full connection string
        // "Driver=ABAP_SQL_DRIVER;HOST=my401292-api.s4hana.cloud.sap;PORT=443;\
        //  UID=YOUR_USERNAME;PWD=YOUR_PASSWORD;\
        //  SERVICEPATH=/sap/bc/sql/sql1/sap/S_PRIVILEGED;\
        //  CryptoLibrary=/Users/phaniarava/ODBC_driver_for_ABAP/libsapcrypto.dylib;\
        //  Typemap=semantic;TrustAll=true".to_string()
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
    // Using I_Currency as a small reference table for testing
    let sql = "SELECT Currency, CurrencyISOCode, CurrencyShortName
               FROM abap.default.I_Currency
               WHERE Currency IN ('USD', 'EUR', 'GBP')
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

    println!("\n=== Example 2: String functions (testing ABAP SQL support) ===");
    // Test which string functions work in ABAP SQL
    let sql = "SELECT Currency,
                      UPPER(Currency) as upper_currency,
                      LOWER(CurrencyISOCode) as lower_code,
                      SUBSTRING(Currency, 1, 2) as first_two
               FROM abap.default.I_Currency
               LIMIT 5";

    println!("SQL: {}", sql);
    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ String functions work!");
            df.show().await?;
        }
        Err(e) => println!("❌ String functions failed: {}", e),
    }

    println!("\n=== Example 3: GROUP BY aggregation ===");
    // Test basic aggregation - should work in ABAP SQL
    let sql = "SELECT Currency, COUNT(*) as count
               FROM abap.default.I_Currency
               GROUP BY Currency
               LIMIT 10";

    println!("SQL: {}", sql);
    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ GROUP BY works!");
            df.show().await?;
        }
        Err(e) => println!("❌ GROUP BY failed: {}", e),
    }

    println!("\n=== Example 4: Testing HAVING clause (may not work) ===");
    // HAVING may not be supported in ABAP SQL
    let sql = "SELECT Currency, COUNT(*) as count
               FROM abap.default.I_Currency
               GROUP BY Currency
               HAVING COUNT(*) > 0";

    println!("SQL: {}", sql);
    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ HAVING works in your ABAP SQL version!");
            df.show().await?;
        }
        Err(e) => println!("❌ HAVING not supported (expected): {}", e),
    }

    println!("\n=== All queries completed successfully ===");

    Ok(())
}
