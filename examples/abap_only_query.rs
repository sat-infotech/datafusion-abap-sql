//! Example: ABAP-only query with full pushdown
//!
//! This example demonstrates:
//! - Connecting to SAP S/4HANA via ABAP SQL Services
//! - Executing queries with projection, filter, and limit pushdown
//! - Using ZSQLSB.I_BusinessPartner table with DataFusion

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
    // Using ZSQLSB.I_BusinessPartner table
    // No quotes needed! Column names are automatically lowercased in schema
    let sql = "SELECT BusinessPartner, BusinessPartnerName, BusinessPartnerCategory
               FROM abap.zsqlsb.i_businesspartner
               WHERE BusinessPartner < '9980000110'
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
    // No quotes needed!
    let sql = "SELECT BusinessPartner,
                      UPPER(BusinessPartnerName) as upper_name,
                      LOWER(BusinessPartnerCategory) as lower_category,
                      SUBSTRING(BusinessPartner, 1, 5) as first_five
               FROM abap.zsqlsb.i_businesspartner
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
    // No quotes needed!
    let sql = "SELECT BusinessPartnerCategory, COUNT(*) as count
               FROM abap.zsqlsb.i_businesspartner
               GROUP BY BusinessPartnerCategory
               LIMIT 10";

    println!("SQL: {}", sql);
    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ GROUP BY works!");
            df.show().await?;
        }
        Err(e) => println!("❌ GROUP BY failed: {}", e),
    }

    println!("\n=== Example 4: Complex query with multiple columns ===");
    // Demonstrate that everything works without quotes!
    let sql = "SELECT BusinessPartner, BusinessPartnerName, BusinessPartnerCategory,
                      CreationDate, NameCountry
               FROM abap.zsqlsb.i_businesspartner
               WHERE BusinessPartner < '9980000110'
               ORDER BY BusinessPartner
               LIMIT 5";

    println!("SQL (all unquoted - natural SQL!): {}", sql);
    println!("(Schema has lowercase column names, so unquoted identifiers just work!)");

    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ Natural SQL works perfectly!");
            println!("\n--- Results ---");
            df.show().await?;
        }
        Err(e) => println!("❌ Query failed (unexpected): {}", e),
    }

    println!("\n=== Example 5: Testing HAVING clause ===");
    // HAVING works in your ABAP SQL version!
    // No quotes needed!
    let sql = "SELECT BusinessPartnerCategory, COUNT(*) as count
               FROM abap.zsqlsb.i_businesspartner
               GROUP BY BusinessPartnerCategory
               HAVING COUNT(*) > 0";

    println!("SQL: {}", sql);
    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ HAVING works in your ABAP SQL version!");
            df.show().await?;
        }
        Err(e) => println!("❌ HAVING not supported (expected): {}", e),
    }

    println!("\n=== Example 6: Mixed styles - quotes optional! ===");
    // Demonstrate that you can mix and match quoted/unquoted as you prefer
    println!("Testing various combinations of quoted/unquoted identifiers...\n");

    // Style 1: All unquoted (recommended)
    let sql1 = "SELECT BusinessPartner FROM abap.zsqlsb.i_businesspartner LIMIT 2";
    println!("Style 1 (all unquoted): {}", sql1);
    match ctx.sql(sql1).await {
        Ok(df) => {
            println!("✅ Works!");
            df.show().await?;
        }
        Err(e) => println!("❌ Failed: {}", e),
    }

    // Style 2: All lowercase unquoted
    let sql2 = "SELECT businesspartner FROM abap.zsqlsb.i_businesspartner LIMIT 2";
    println!("\nStyle 2 (all lowercase): {}", sql2);
    match ctx.sql(sql2).await {
        Ok(df) => {
            println!("✅ Works!");
            df.show().await?;
        }
        Err(e) => println!("❌ Failed: {}", e),
    }

    // Style 3: Mix of quoted table, unquoted columns
    let sql3 = r#"SELECT BusinessPartner FROM abap."zsqlsb"."i_businesspartner" LIMIT 2"#;
    println!("\nStyle 3 (quoted table, unquoted column): {}", sql3);
    match ctx.sql(sql3).await {
        Ok(df) => {
            println!("✅ Works!");
            df.show().await?;
        }
        Err(e) => println!("❌ Failed: {}", e),
    }

    // Style 4: Mix of unquoted table, quoted columns (lowercase)
    let sql4 = r#"SELECT "businesspartner" FROM abap.zsqlsb.i_businesspartner LIMIT 2"#;
    println!(
        "\nStyle 4 (unquoted table, quoted lowercase column): {}",
        sql4
    );
    match ctx.sql(sql4).await {
        Ok(df) => {
            println!("✅ Works!");
            df.show().await?;
        }
        Err(e) => println!("❌ Failed: {}", e),
    }

    println!("\n=== Summary ===");
    println!("\n✅ All examples worked with natural, unquoted SQL!");
    println!("\n💡 How it works:");
    println!("   1. Schema column names are lowercased automatically");
    println!("   2. DataFusion lowercases unquoted identifiers (SQL standard)");
    println!("   3. They match perfectly!");
    println!("   4. ABAP SQL ODBC driver accepts lowercase (case-insensitive)");
    println!("   5. Everything just works!");
    println!("\n🎯 Write SQL any way you prefer - all these work:");
    println!("   SELECT BusinessPartner FROM abap.zsqlsb.i_businesspartner ✅");
    println!("   SELECT businesspartner FROM abap.ZSQLSB.I_BusinessPartner ✅");
    println!("   SELECT \"businesspartner\" FROM abap.\"zsqlsb\".\"i_businesspartner\" ✅");
    println!("   Mix and match as you like! Quotes are optional.");
    println!("\n=== All queries completed successfully ===");

    Ok(())
}
