//! Demonstrates aggregate pushdown optimization
//!
//! This example shows how GROUP BY queries are pushed down to SAP HANA
//! for optimal performance.
//!
//! Run with:
//! ```bash
//! export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};ServerNode=your-server:443;..."
//! cargo run --example aggregate_pushdown_demo
//! ```

use datafusion::prelude::*;
use datafusion_abap_sql::{AbapCatalogProvider, AbapConnectionConfig, PushAggregateToAbap};
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter("datafusion_abap_sql=debug")
        .init();

    // Get connection string from environment
    let conn_str = env::var("ABAP_ODBC_CONNECTION_STRING").unwrap_or_else(|_| {
        // Default: Use DSN from odbc.ini
        "DSN=S4_ABAP_SQL;UID=YOUR_USERNAME;PWD=YOUR_PASSWORD".to_string()
    });

    println!("🚀 DataFusion ABAP SQL - Aggregate Pushdown Demo\n");

    // Create ABAP catalog
    let config = AbapConnectionConfig::new(conn_str.clone()).with_batch_size(10000);
    let catalog = AbapCatalogProvider::try_new(config).await?;

    // Create DataFusion context and register optimizer rule
    let ctx = SessionContext::new();

    // Register the aggregate pushdown optimizer rule
    ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));

    ctx.register_catalog("abap", Arc::new(catalog));

    println!("📊 Example 1: Simple GROUP BY with COUNT");
    println!("=========================================\n");

    let df = ctx
        .sql(
            "SELECT Status, COUNT(*) as customer_count
             FROM abap.default.ZI_CUSTOMER
             GROUP BY Status",
        )
        .await?;

    println!("📋 Logical Plan:");
    println!("{}\n", df.logical_plan().display_indent());

    println!("⚡ Physical Plan (shows aggregate pushdown):");
    df.clone().explain(false, false)?.show().await?;

    println!("\n📊 Results:");
    df.show_limit(10).await?;

    println!("\n\n📊 Example 2: GROUP BY with Multiple Aggregates");
    println!("================================================\n");

    let df = ctx
        .sql(
            "SELECT
                Country,
                COUNT(*) as customer_count,
                SUM(Revenue) as total_revenue,
                AVG(Revenue) as avg_revenue,
                MIN(Revenue) as min_revenue,
                MAX(Revenue) as max_revenue
             FROM abap.default.ZI_CUSTOMER
             GROUP BY Country",
        )
        .await?;

    println!("📋 Logical Plan:");
    println!("{}\n", df.logical_plan().display_indent());

    println!("⚡ Physical Plan:");
    df.clone().explain(false, false)?.show().await?;

    println!("\n📊 Results:");
    df.show_limit(10).await?;

    println!("\n\n📊 Example 3: GROUP BY with WHERE Filter");
    println!("=========================================\n");

    let df = ctx
        .sql(
            "SELECT
                Status,
                Country,
                COUNT(*) as customer_count,
                AVG(Revenue) as avg_revenue
             FROM abap.default.ZI_CUSTOMER
             WHERE Country IN ('US', 'DE', 'GB')
             GROUP BY Status, Country
             ORDER BY Country, avg_revenue DESC",
        )
        .await?;

    println!("📋 Logical Plan:");
    println!("{}\n", df.logical_plan().display_indent());

    println!("⚡ Physical Plan:");
    df.clone().explain(false, false)?.show().await?;

    println!("\n📊 Results:");
    df.show_limit(20).await?;

    println!("\n\n📊 Example 4: Comparison - With vs Without Pushdown");
    println!("====================================================\n");

    // Create context WITHOUT optimizer rule
    let config2 = AbapConnectionConfig::new(conn_str).with_batch_size(10000);
    let catalog2 = AbapCatalogProvider::try_new(config2).await?;
    let ctx_no_opt = SessionContext::new();
    ctx_no_opt.register_catalog("abap", Arc::new(catalog2));

    println!("❌ WITHOUT Aggregate Pushdown:");
    println!("--------------------------------");
    let df_no_opt = ctx_no_opt
        .sql(
            "SELECT Status, COUNT(*) as cnt
             FROM abap.default.ZI_CUSTOMER
             GROUP BY Status",
        )
        .await?;

    df_no_opt.explain(false, false)?.show().await?;

    println!("\n✅ WITH Aggregate Pushdown:");
    println!("----------------------------");
    let df_opt = ctx
        .sql(
            "SELECT Status, COUNT(*) as cnt
             FROM abap.default.ZI_CUSTOMER
             GROUP BY Status",
        )
        .await?;

    df_opt.explain(false, false)?.show().await?;

    println!("\n✨ Performance Impact:");
    println!("   • Without pushdown: Fetches ALL rows, groups in memory");
    println!("   • With pushdown: Only fetches grouped results (10-100x faster)");
    println!("   • Network transfer: Reduced by orders of magnitude");
    println!("   • Memory usage: Minimal (only final aggregates)");

    println!("\n\n📊 Example 5: COUNT DISTINCT");
    println!("============================\n");

    let df = ctx
        .sql(
            "SELECT
                Status,
                COUNT(DISTINCT Country) as unique_countries,
                COUNT(*) as total_customers
             FROM abap.default.ZI_CUSTOMER
             GROUP BY Status",
        )
        .await?;

    println!("📋 Logical Plan:");
    println!("{}\n", df.logical_plan().display_indent());

    println!("⚡ Physical Plan:");
    df.clone().explain(false, false)?.show().await?;

    println!("\n📊 Results:");
    df.show_limit(10).await?;

    println!("\n\n✅ Demo Complete!");
    println!("\n💡 Key Takeaways:");
    println!("   1. GROUP BY queries are automatically pushed to SAP HANA");
    println!("   2. Supports COUNT, SUM, AVG, MIN, MAX, COUNT DISTINCT");
    println!("   3. Can combine with WHERE filters (also pushed down)");
    println!("   4. Massive performance improvement for large datasets");
    println!("   5. No code changes needed - just register the optimizer rule!");

    Ok(())
}
