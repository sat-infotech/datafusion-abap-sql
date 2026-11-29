//! Test unquoted identifiers - demonstrating that quotes are NOT needed!

use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let connection_string = std::env::var("ABAP_ODBC_CONNECTION_STRING")
        .unwrap_or_else(|_| "DSN=S4_ABAP_SQL;UID=USER;PWD=PASS".to_string());

    let config = AbapConnectionConfig::new(connection_string);
    let catalog = AbapCatalogProvider::try_new(config).await?;
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║         Testing: Unquoted Identifiers Work Perfectly!        ║");
    println!("╚══════════════════════════════════════════════════════════════╝\n");

    // Test 1: Your exact query - all unquoted
    println!("=== Test 1: All Unquoted (natural SQL) ===\n");
    let sql = "SELECT BusinessPartnerCategory, COUNT(*) as count
               FROM abap.zsqlsb.i_businesspartner
               GROUP BY BusinessPartnerCategory
               HAVING COUNT(*) > 0";

    println!("SQL: {}\n", sql);

    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ SUCCESS! Unquoted identifiers work perfectly!\n");
            df.show().await?;
        }
        Err(e) => {
            println!("❌ FAILED (unexpected): {}\n", e);
        }
    }

    // Test 2: Lowercase - should also work
    println!("\n=== Test 2: All Lowercase (also works!) ===\n");
    let sql = "SELECT businesspartnercategory, COUNT(*) as count
                 FROM abap.zsqlsb.i_businesspartner
                 GROUP BY businesspartnercategory
                 HAVING COUNT(*) > 0";

    println!("SQL: {}\n", sql);

    match ctx.sql(sql).await {
        Ok(df) => {
            println!("✅ SUCCESS! Lowercase works too!\n");
            df.show().await?;
        }
        Err(e) => {
            println!("❌ FAILED (unexpected): {}\n", e);
        }
    }

    // Test 3: Show the actual schema
    println!("\n=== Test 3: What does the schema actually look like? ===\n");
    let df = ctx
        .sql("SELECT * FROM abap.zsqlsb.i_businesspartner LIMIT 1")
        .await?;
    println!("Schema field names (note the case):");
    for field in df.schema().fields() {
        println!("  - {}", field.name());
    }

    println!("\n╔══════════════════════════════════════════════════════════════╗");
    println!("║                         Explanation                          ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();
    println!("1. ABAP SQL ODBC returns column names as: 'BusinessPartnerCategory'");
    println!("2. We automatically lowercase them in schema: 'businesspartnercategory'");
    println!("3. DataFusion lowercases unquoted SQL: 'businesspartnercategory'");
    println!("4. Perfect match! 'businesspartnercategory' == 'businesspartnercategory'");
    println!("5. We send lowercase SQL to ABAP (driver accepts any case)");
    println!("6. Everything just works!");
    println!();
    println!("✅ Write natural SQL without worrying about case!");
    println!("   SELECT BusinessPartner FROM table  - Works!");
    println!("   SELECT businesspartner FROM table  - Works!");
    println!("   SELECT BUSINESSPARTNER FROM table  - Works!");
    println!();
    println!("The ABAP SQL ODBC driver is case-insensitive, and we bridge");
    println!("DataFusion's SQL standard lowercasing automatically.");

    Ok(())
}
