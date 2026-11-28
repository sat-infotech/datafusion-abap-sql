# DataFusion ABAP SQL - Quick Reference

## Installation

```toml
[dependencies]
datafusion-abap-sql = "0.1"
datafusion = "43.0"
tokio = { version = "1", features = ["full"] }
```

## Basic Setup

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Configure connection
    let config = AbapConnectionConfig::new(
        std::env::var("ABAP_ODBC_CONNECTION_STRING")?
    );
    
    // 2. Create catalog
    let catalog = AbapCatalogProvider::try_new(config).await?;
    
    // 3. Register with DataFusion
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));
    
    // 4. Query
    let df = ctx.sql("SELECT * FROM abap.default.TABLE").await?;
    df.show().await?;
    
    Ok(())
}
```

## Connection String Format

```
Driver={HDBODBC};
Host=<host>;
Port=<port>;
TypeMap=semantic;
Client=<client>;
User=<user>;
Pwd=<password>;
ServicePath=/sap/bc/sql/sql1/sap/<CDS_VIEW>
```

## Configuration Options

```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_batch_size(65536)         // Records per batch
    .with_query_timeout(300)        // Seconds
    .with_connection_timeout(30);   // Seconds
```

## Common Queries

### Simple Query
```rust
ctx.sql("
    SELECT CustomerID, CustomerName, Country
    FROM abap.default.ZI_CUSTOMER
    WHERE Country = 'US'
    LIMIT 100
").await?
```

### Join (Pushed to HANA)
```rust
ctx.sql("
    SELECT c.CustomerName, o.OrderID
    FROM abap.default.ZI_CUSTOMER c
    JOIN abap.default.ZI_ORDER o ON c.CustomerID = o.CustomerID
    WHERE c.Country = 'US'
").await?
```

### Aggregation (Pushed to HANA)
```rust
ctx.sql("
    SELECT Country, COUNT(*) as total
    FROM abap.default.ZI_CUSTOMER
    GROUP BY Country
    ORDER BY total DESC
").await?
```

### Federated Query
```rust
// Register local table
ctx.register_parquet("enrichment", "data.parquet", 
    ParquetReadOptions::default()).await?;

// Join ABAP + Parquet (in-memory)
ctx.sql("
    SELECT c.CustomerID, c.CustomerName, e.segment
    FROM abap.default.ZI_CUSTOMER c
    JOIN enrichment e ON c.CustomerID = e.customer_id
").await?
```

## Verify Pushdown

```rust
let df = ctx.sql("...").await?;

// Show execution plan
df.explain(false, false)?.show().await?;

// Look for "AbapExec" = pushdown succeeded
// Look for "HashJoin" = in-memory join
```

## Supported Pushdown Operations

| Operation | Example | Pushed? |
|-----------|---------|---------|
| Projection | `SELECT col1, col2` | ✅ |
| Filter | `WHERE col = 'value'` | ✅ |
| Comparison | `col > 10` | ✅ |
| Logic | `AND`, `OR`, `NOT` | ✅ |
| Null check | `IS NULL`, `IS NOT NULL` | ✅ |
| Like | `LIKE 'A%'` | ✅ |
| In | `IN (1, 2, 3)` | ✅ |
| Between | `BETWEEN 1 AND 10` | ✅ |
| Limit | `LIMIT 100` | ✅ |
| Join (ABAP↔ABAP) | `JOIN abap.table` | ✅ |
| Aggregation | `COUNT`, `SUM`, `AVG` | ✅ |
| UDF | `UPPER(col)` | ❌ |
| Join (ABAP↔other) | `JOIN parquet_table` | ❌ |

## Streaming Large Results

```rust
// Don't do this for large results (loads all into memory)
let results = df.collect().await?;  // ❌

// Do this instead (streams data)
let mut stream = df.execute_stream().await?;  // ✅
while let Some(batch) = stream.next().await {
    let batch = batch?;
    // Process batch incrementally
}
```

## SAP Type Mappings

| SAP Type | Arrow Type | Notes |
|----------|------------|-------|
| DATS | Date32 | YYYYMMDD → date |
| TIMS | Utf8 | HHMMSS time |
| CURR | Decimal128 | Currency |
| QUAN | Decimal128 | Quantity |
| NUMC | Utf8 | Numeric text |
| CHAR | Utf8 | String |
| INT4 | Int32 | Integer |
| FLTP | Float64 | Float |

## Error Handling

```rust
use datafusion_abap_sql::AbapError;

match catalog.table("MISSING").await {
    Ok(Some(table)) => { /* use table */ }
    Ok(None) => println!("Table not found"),
    Err(AbapError::Odbc(e)) => println!("ODBC error: {}", e),
    Err(AbapError::SchemaInference(e)) => println!("Schema error: {}", e),
    Err(e) => println!("Other error: {}", e),
}
```

## Logging

```rust
// Enable tracing
tracing_subscriber::fmt()
    .with_env_filter("datafusion_abap_sql=debug")
    .init();

// Or via env var
// RUST_LOG=datafusion_abap_sql=debug cargo run
```

## Testing

```bash
# Unit tests
cargo test --lib

# Integration tests (requires ODBC connection)
export ABAP_ODBC_CONNECTION_STRING="..."
cargo test --test integration_tests -- --ignored

# Examples
cargo run --example abap_only_query
cargo run --example federated_query
```

## Performance Tips

1. **Filter Early**: Push filters to reduce data movement
   ```rust
   // Good ✅
   WHERE Country = 'US' AND Status = 'ACTIVE'
   ```

2. **Select Specific Columns**: Avoid `SELECT *`
   ```rust
   // Good ✅
   SELECT CustomerID, CustomerName
   
   // Avoid ❌
   SELECT *
   ```

3. **Tune Batch Size**: Match your network/memory
   ```rust
   config.with_batch_size(100000)  // For wide tables
   ```

4. **Use LIMIT**: For exploratory queries
   ```rust
   SELECT * FROM large_table LIMIT 100
   ```

## Common Issues & Solutions

### "Failed to connect"
- Check ODBC driver: `odbcinst -q -d`
- Verify network connectivity
- Check credentials and permissions
- Verify ServicePath is correct

### "Schema inference error"
- Ensure table exists in SAP
- Check SELECT permission
- Verify view is activated
- Try `TypeMap=semantic` in connection string

### "Query timeout"
- Increase timeout: `.with_query_timeout(600)`
- Add more selective filters
- Check HANA system load

### "Out of memory"
- Use streaming: `execute_stream()` not `collect()`
- Reduce batch size: `.with_batch_size(10000)`
- Add `LIMIT` clause
- Filter more aggressively

## Environment Variables

```bash
# Connection string
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."

# Logging
export RUST_LOG="datafusion_abap_sql=debug,datafusion=info"

# Optional: Rust backtrace
export RUST_BACKTRACE=1
```

## Project Structure

```
src/
├── lib.rs           # Entry point
├── connection.rs    # Connection pooling
├── schema.rs        # Schema discovery
├── sql.rs           # SQL generation
├── table.rs         # TableProvider
├── exec.rs          # ExecutionPlan
├── federation.rs    # Federation support
├── catalog.rs       # Catalog/Schema
└── error.rs         # Error types
```

## Resources

- **Documentation**: `cargo doc --open`
- **Examples**: `examples/` directory
- **Getting Started**: `GETTING_STARTED.md`
- **Contributing**: `CONTRIBUTING.md`
- **Full README**: `README.md`

## Code Examples by Use Case

### Data Engineering Pipeline
```rust
// Extract from SAP, transform, load to data lake
let df = ctx.sql("SELECT * FROM abap.default.SALES").await?;
let transformed = df.filter(col("Amount").gt(lit(1000)))?;
transformed.write_parquet("s3://bucket/sales/").await?;
```

### Real-Time Dashboard
```rust
// Stream updates efficiently
let mut stream = ctx.sql("SELECT * FROM abap.default.ORDERS").await?
    .execute_stream().await?;
while let Some(batch) = stream.next().await {
    update_dashboard(batch?).await?;
}
```

### Ad-Hoc Analytics
```rust
// Interactive exploration
let df = ctx.sql("
    SELECT Country, AVG(Revenue) as avg_rev
    FROM abap.default.CUSTOMERS
    GROUP BY Country
    HAVING avg_rev > 50000
").await?;
df.show().await?;
```

### Data Enrichment
```rust
// Combine SAP with external data
ctx.register_csv("enrichment", "enrichment.csv", CsvReadOptions::default()).await?;
let df = ctx.sql("
    SELECT s.*, e.segment
    FROM abap.default.CUSTOMERS s
    JOIN enrichment e ON s.customer_id = e.id
").await?;
```

## Security Checklist

- [ ] Credentials in vault, not in code
- [ ] TLS enabled (`encrypt=true`)
- [ ] Query timeouts configured
- [ ] Minimum required permissions
- [ ] Logging sanitized (no credentials)
- [ ] Network access restricted

---

**Quick Start Command:**
```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo run --example abap_only_query
```
