# Getting Started with DataFusion ABAP SQL

This guide walks you through setting up and using the DataFusion ABAP SQL library.

## Table of Contents

1. [Prerequisites](#prerequisites)
2. [Installation](#installation)
3. [Configuration](#configuration)
4. [Your First Query](#your-first-query)
5. [Understanding Pushdown](#understanding-pushdown)
6. [Federated Queries](#federated-queries)
7. [Troubleshooting](#troubleshooting)

## Prerequisites

### 1. SAP HANA ODBC Driver

You need the SAP HANA Client with ODBC support installed on your system.

**Download:**
- Visit [SAP Support Portal](https://support.sap.com/)
- Navigate to Software Downloads
- Search for "SAP HANA CLIENT"
- Download the appropriate version for your OS

**Installation (Linux/macOS):**
```bash
# Extract the downloaded archive
tar -xzf hanaclient-*.tar.gz
cd SAP_HANA_CLIENT

# Run the installer
./hdbinst

# Add to your environment (add to ~/.bashrc or ~/.zshrc)
export PATH=$PATH:/usr/sap/hdbclient
export LD_LIBRARY_PATH=$LD_LIBRARY_PATH:/usr/sap/hdbclient
```

**Installation (Windows):**
- Run the installer executable
- Follow the installation wizard
- The ODBC driver will be automatically registered

**Verify Installation:**
```bash
# Check ODBC driver is available
odbcinst -q -d | grep -i hdb  # Linux/macOS
```

### 2. SAP S/4HANA Access

You need:
- SAP S/4HANA Cloud or On-Premise system access
- ABAP SQL Services enabled
- Valid user credentials with query permissions
- Network access to the SAP system (firewall rules configured)

### 3. Rust Development Environment

```bash
# Install Rust (if not already installed)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Verify installation
rustc --version
cargo --version
```

## Installation

### Create a New Project

```bash
cargo new my-abap-query
cd my-abap-query
```

### Add Dependencies

Edit `Cargo.toml`:

```toml
[dependencies]
datafusion-abap-sql = "0.1"
datafusion = "43.0"
tokio = { version = "1", features = ["full"] }
tracing-subscriber = "0.3"
anyhow = "1.0"
```

## Configuration

### Connection String Format

The connection string follows the ODBC DSN-less connection format:

```
Driver={HDBODBC};
Host=<your-sap-host>;
Port=<port>;
TypeMap=semantic;
Client=<client-number>;
User=<username>;
Pwd=<password>;
ServicePath=/sap/bc/sql/sql1/sap/<CDS_VIEW>
```

### Environment Variable Setup

Create a `.env` file (don't commit this to git!):

```bash
ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};Host=api.example.com;Port=443;TypeMap=semantic;Client=100;User=QUERYUSER;Pwd=YourPassword123;ServicePath=/sap/bc/sql/sql1/sap/ZI_CUSTOMER"
```

### Connection Parameters Explained

| Parameter | Description | Example |
|-----------|-------------|---------|
| Driver | ODBC driver name | `{HDBODBC}` |
| Host | SAP system hostname/URL | `api.example.com` |
| Port | Connection port | `443` (HTTPS), `30015` (HANA) |
| TypeMap | Type mapping mode | `semantic` (recommended) |
| Client | SAP client number | `100`, `200`, etc. |
| User | SAP username | Your SAP user ID |
| Pwd | SAP password | Your password |
| ServicePath | ABAP SQL Service path | `/sap/bc/sql/sql1/sap/<VIEW>` |

### Additional Options

```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_batch_size(65536)         // Tune based on row size
    .with_query_timeout(300)        // 5 minutes
    .with_connection_timeout(30);   // 30 seconds
```

## Your First Query

Create `src/main.rs`:

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    tracing_subscriber::fmt::init();

    // Load connection string from environment
    let connection_string = std::env::var("ABAP_ODBC_CONNECTION_STRING")
        .expect("Set ABAP_ODBC_CONNECTION_STRING environment variable");

    // Create configuration
    let config = AbapConnectionConfig::new(connection_string)
        .with_batch_size(10000)
        .with_query_timeout(300);

    println!("Connecting to SAP HANA...");
    
    // Create ABAP catalog
    let catalog = AbapCatalogProvider::try_new(config).await?;
    
    println!("Connected successfully!");

    // Create DataFusion context and register catalog
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    // Execute a simple query
    println!("\nExecuting query...");
    let df = ctx
        .sql("SELECT * FROM abap.default.T001 LIMIT 5")
        .await?;

    // Show results
    df.show().await?;

    println!("\nQuery completed successfully!");

    Ok(())
}
```

### Run Your First Query

```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo run
```

## Understanding Pushdown

Pushdown optimization sends operations to SAP HANA instead of processing in Rust.

### Good Pushdown (Executed on HANA)

```rust
// ✅ All these push down to HANA
let df = ctx.sql(r#"
    SELECT CustomerID, CustomerName, Country
    FROM abap.default.ZI_CUSTOMER
    WHERE Country = 'US'
      AND Status = 'ACTIVE'
      AND CreatedDate >= DATE '2024-01-01'
    ORDER BY CustomerName
    LIMIT 100
"#).await?;
```

### Verifying Pushdown

```rust
// Show execution plan
let plan = df.explain(false, false)?;
plan.show().await?;

// Look for "AbapExec" node - this means pushdown worked!
```

### What Pushes Down?

✅ **Supported (pushed to HANA):**
- Column projection: `SELECT col1, col2`
- Filters: `WHERE col = value`, `col IN (...)`, `col BETWEEN ... AND ...`
- Comparisons: `=`, `!=`, `<`, `<=`, `>`, `>=`
- Logic: `AND`, `OR`, `NOT`
- Null checks: `IS NULL`, `IS NOT NULL`
- Pattern matching: `LIKE`
- Limits: `LIMIT N`
- Joins between ABAP tables
- Aggregations: `COUNT`, `SUM`, `AVG`, `MIN`, `MAX`, `GROUP BY`

❌ **Not Supported (computed in Rust):**
- UDFs: `UPPER(col)`, custom functions
- Complex expressions DataFusion can't translate
- Joins between ABAP and non-ABAP tables (federated)

## Federated Queries

Combine ABAP data with other sources seamlessly.

### Example: ABAP + Parquet

```rust
// Register ABAP catalog
let abap_catalog = AbapCatalogProvider::try_new(config).await?;
ctx.register_catalog("abap", Arc::new(abap_catalog));

// Register Parquet file
ctx.register_parquet(
    "enrichment",
    "data/customer_enrichment.parquet",
    ParquetReadOptions::default(),
).await?;

// Join them!
let df = ctx.sql(r#"
    SELECT 
        c.CustomerID,
        c.CustomerName,
        c.Country,
        e.segment,
        e.lifetime_value
    FROM abap.default.ZI_CUSTOMER c
    JOIN enrichment e ON c.CustomerID = e.customer_id
    WHERE c.Country = 'US'
"#).await?;

df.show().await?;
```

### How Federation Works

1. **ABAP filter pushdown**: `WHERE c.Country = 'US'` executes on HANA
2. **Data retrieval**: Filtered ABAP data streamed to Rust
3. **Local join**: DataFusion performs HashJoin with Parquet data
4. **Result**: Combined dataset ready for analysis

### Federation Best Practices

1. **Filter ABAP tables first** - reduce data movement
2. **Put smaller tables on the right** - optimize join performance
3. **Use proper join keys** - ensure data types match
4. **Monitor execution plans** - verify pushdown is working

## Troubleshooting

### Connection Errors

**Problem**: `Failed to connect to ABAP SQL service`

**Solutions**:
1. Verify ODBC driver is installed: `odbcinst -q -d`
2. Check network connectivity: `ping <sap-host>`
3. Verify credentials are correct
4. Check firewall rules allow connection
5. Verify ServicePath is correct for your CDS view

### Schema Discovery Fails

**Problem**: `Schema inference error: Failed to execute schema query`

**Solutions**:
1. Ensure table/view exists in SAP
2. Check you have SELECT permission
3. Verify the view is activated in SAP
4. Try querying the table directly in SAP GUI first

### Slow Query Performance

**Problem**: Queries take too long

**Solutions**:
1. Check execution plan: `df.explain(false, false)?.show().await?`
2. Verify filters are pushed down (look for `AbapExec` with SQL)
3. Tune batch size: `.with_batch_size(100000)`
4. Add indexes in SAP HANA for filter columns
5. Reduce result set with better filters

### Type Mismatch Errors

**Problem**: `Arrow error: Invalid type conversion`

**Solutions**:
1. Use `TypeMap=semantic` in connection string
2. Check SAP type mappings in documentation
3. Explicitly cast types if needed: `CAST(col AS VARCHAR)`

### Memory Issues

**Problem**: Out of memory with large result sets

**Solutions**:
1. Use `LIMIT` to reduce result size
2. Process in batches
3. Tune `batch_size` to smaller value
4. Use streaming instead of `collect()`

```rust
// Good for large results - streams data
let mut stream = df.execute_stream().await?;
while let Some(batch) = stream.next().await {
    let batch = batch?;
    // Process batch
}

// Avoid for large results - loads all into memory
let results = df.collect().await?;  // ❌ Can OOM
```

## Next Steps

1. Explore the [examples](examples/) directory
2. Read the [full documentation](README.md)
3. Try the federated query example
4. Build your own integration!

## Getting Help

- Check the [README](README.md) for detailed documentation
- Review [examples](examples/) for common patterns
- Open an issue on GitHub for bugs
- Consult DataFusion docs for query optimization tips

## Security Checklist

Before deploying:

- [ ] Credentials stored securely (not in code)
- [ ] Connection string uses environment variables
- [ ] TLS/SSL enabled for production
- [ ] Query timeouts configured
- [ ] Proper error handling implemented
- [ ] Logging doesn't expose sensitive data
- [ ] User has minimum required permissions
