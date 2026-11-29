# Getting Started

Quick start guide for DataFusion ABAP SQL.

---

## Prerequisites

### 1. Install ODBC Driver Manager

```bash
# Ubuntu/Debian
sudo apt-get install unixodbc-dev unixodbc

# macOS
brew install unixodbc

# Windows
# Built-in - no installation needed
```

### 2. Install ABAP SQL ODBC Driver

1. Download **ABAP SQL ODBC Driver** from SAP Support Portal
   - **Not** the HANA Client ODBC driver (HDBODBC)
   - Look for "ODBC driver for ABAP" or "ABAP SQL ODBC driver"
2. Extract driver files (e.g., to `/opt/abap_driver` or `~/ODBC_driver_for_ABAP`)
3. Required files:
   - `ODBC_driver_for_ABAP.dylib` (macOS) or `.so` (Linux)
   - `libsapcrypto.dylib/.so`
   - `libregexpcre2.dylib/.so`
   - ICU libraries (libicu*.dylib/.so)

**Important:** The ABAP SQL ODBC driver is different from HANA ODBC driver:
- ABAP SQL driver connects via HTTPS to ABAP SQL Services
- HANA driver connects directly to HANA database
- This library requires the **ABAP SQL driver**

### 3. Verify ODBC Installation

```bash
# List available drivers
odbcinst -q -d

# Should show ABAP_SQL_DRIVER or similar:
# [ABAP_SQL_DRIVER]
# Driver=/path/to/ODBC_driver_for_ABAP.dylib
```

---

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
datafusion-abap-sql = "0.3"
datafusion = "56.0"
tokio = { version = "1", features = ["full"] }
```

---

## Basic Usage

### 1. Simple Query

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Configure connection
    let config = AbapConnectionConfig::new(
        "Driver={HDBODBC};\
         Host=your-host.com;\
         Port=443;\
         TypeMap=semantic;\
         Client=100;\
         User=YOUR_USER;\
         Pwd=YOUR_PASSWORD;\
         ServicePath=/sap/bc/sql/sql1/sap/YOUR_CDS_VIEW"
            .to_string(),
    );

    // Create catalog
    let catalog = AbapCatalogProvider::try_new(config).await?;

    // Register with DataFusion
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    // Run query
    let df = ctx
        .sql("SELECT * FROM abap.default.YOUR_CDS_VIEW LIMIT 10")
        .await?;

    df.show().await?;

    Ok(())
}
```

---

## Connection Configuration

### Connection String Format

```
Driver={HDBODBC};
Host=<hostname>;
Port=<port>;
TypeMap=semantic;
Client=<client_number>;
User=<username>;
Pwd=<password>;
ServicePath=/sap/bc/sql/sql1/sap/<CDS_VIEW>
```

### Advanced Configuration

```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_batch_size(65536)              // Records per batch (default: 65536)
    .with_query_timeout(300)             // Query timeout in seconds
    .with_connection_timeout(30);        // Connection timeout in seconds
```

### Environment Variables

```bash
# Set connection string in environment
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};Host=..."

# Use in code
let config = AbapConnectionConfig::from_env()?;
```

---

## Common Patterns

### Filter Pushdown

```rust
// All WHERE clauses push to SAP HANA
let df = ctx
    .sql(
        "SELECT CustomerID, CustomerName, Country 
         FROM abap.default.Customer 
         WHERE Country = 'US' 
           AND Status = 'ACTIVE'
           AND Revenue > 100000
         ORDER BY Revenue DESC
         LIMIT 100",
    )
    .await?;

df.show().await?;
```

### Aggregate Pushdown

```rust
use datafusion_abap_sql::PushAggregateToAbap;

// Enable aggregate pushdown
ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));

// GROUP BY executes on SAP HANA
let df = ctx
    .sql(
        "SELECT 
             Country,
             COUNT(*) as customer_count,
             SUM(Revenue) as total_revenue,
             AVG(Revenue) as avg_revenue
         FROM abap.default.Customer
         GROUP BY Country
         HAVING COUNT(*) > 10",
    )
    .await?;

df.show().await?;
```

### Join Queries

```rust
// Join executes entirely on SAP HANA
let df = ctx
    .sql(
        "SELECT 
             c.CustomerName,
             o.OrderID,
             o.OrderDate,
             o.Amount
         FROM abap.default.Customer c
         INNER JOIN abap.default.Orders o 
             ON c.CustomerID = o.CustomerID
         WHERE c.Country = 'US'
           AND o.OrderDate >= DATE '2024-01-01'",
    )
    .await?;

df.show().await?;
```

### Window Functions

```rust
use datafusion_abap_sql::PushWindowToAbap;

// Enable window function pushdown
ctx.add_optimizer_rule(Arc::new(PushWindowToAbap::new()));

let df = ctx
    .sql(
        "SELECT 
             OrderID,
             CustomerID,
             Amount,
             ROW_NUMBER() OVER (
                 PARTITION BY CustomerID 
                 ORDER BY OrderDate
             ) as row_num,
             SUM(Amount) OVER (
                 PARTITION BY CustomerID 
                 ORDER BY OrderDate
                 ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
             ) as running_total
         FROM abap.default.Orders",
    )
    .await?;

df.show().await?;
```

### Subqueries

```rust
let df = ctx
    .sql(
        "SELECT * FROM abap.default.Customer
         WHERE Country IN (
             SELECT Country FROM abap.default.TopCountries 
             WHERE Rank <= 10
         )
         AND Revenue > (
             SELECT AVG(Revenue) FROM abap.default.Customer
         )",
    )
    .await?;

df.show().await?;
```

### CTEs (Common Table Expressions)

```rust
let df = ctx
    .sql(
        "WITH 
         high_value_customers AS (
             SELECT CustomerID, Revenue
             FROM abap.default.Customer
             WHERE Revenue > 100000
         ),
         recent_orders AS (
             SELECT CustomerID, COUNT(*) as order_count
             FROM abap.default.Orders
             WHERE OrderDate >= DATE '2024-01-01'
             GROUP BY CustomerID
         )
         SELECT 
             c.CustomerID,
             c.Revenue,
             o.order_count
         FROM high_value_customers c
         LEFT JOIN recent_orders o ON c.CustomerID = o.CustomerID",
    )
    .await?;

df.show().await?;
```

### Federated Queries

```rust
// Register local Parquet table
ctx.register_parquet(
    "enrichment_data",
    "/path/to/enrichment.parquet",
    ParquetReadOptions::default(),
)
.await?;

// Join ABAP with local data
let df = ctx
    .sql(
        "SELECT 
             c.CustomerID,
             c.CustomerName,
             c.Revenue,
             e.segment,
             e.lifetime_value
         FROM abap.default.Customer c
         JOIN enrichment_data e ON c.CustomerID = e.customer_id
         WHERE c.Country = 'US'",
    )
    .await?;

df.show().await?;
```

---

## Running Examples

### Basic Query Example

```bash
# Set connection string
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."

# Run example
cargo run --example abap_only_query
```

### Aggregate Pushdown Example

```bash
cargo run --example aggregate_pushdown_demo
```

### Federated Query Example

```bash
cargo run --example federated_query
```

### Scalar Functions Example

```bash
cargo run --example scalar_functions_demo
```

---

## Debugging & Monitoring

### Enable Tracing

```rust
use tracing_subscriber;

tracing_subscriber::fmt()
    .with_env_filter("datafusion_abap_sql=debug")
    .init();
```

### View Query Plans

```rust
let df = ctx.sql("SELECT ...").await?;

// Logical plan
println!("{}", df.logical_plan());

// Physical plan (with execution details)
df.explain(false, false)?.show().await?;

// Optimized plan
df.explain(true, false)?.show().await?;
```

### Verify Pushdown

Look for `AbapExec` nodes in the execution plan:

```
PhysicalPlan:
  AbapExec: SELECT CustomerID, CustomerName FROM Customer WHERE Country = 'US'
```

If you see `TableScan` instead of `AbapExec`, the query is not being pushed down.

---

## Performance Tips

### 1. Use Appropriate Batch Size

```rust
// For narrow tables (few columns)
config.with_batch_size(100000)

// For wide tables (many columns)
config.with_batch_size(10000)
```

### 2. Enable All Optimizer Rules

```rust
use datafusion_abap_sql::*;

ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));
ctx.add_optimizer_rule(Arc::new(PushWindowToAbap::new()));
// Add other custom optimizers as needed
```

### 3. Project Only Needed Columns

```rust
// Good - only fetches 3 columns
SELECT CustomerID, CustomerName, Country FROM Customer

// Bad - fetches all columns
SELECT * FROM Customer
```

### 4. Use Filters Early

```rust
// Good - filter on HANA first
SELECT * FROM Customer 
WHERE Country = 'US' 
  AND Status = 'ACTIVE'
LIMIT 100

// Bad - fetches all then filters
SELECT * FROM Customer LIMIT 100
-- Then filter in DataFusion
```

### 5. Put Large Tables First in Joins

```rust
// Good - filter large ABAP table first
FROM abap.default.LargeTable l
JOIN small_local_table s ON l.id = s.id
WHERE l.date >= DATE '2024-01-01'

// Bad - small table first
FROM small_local_table s
JOIN abap.default.LargeTable l ON s.id = l.id
```

---

## Testing

### Unit Tests

```bash
cargo test
```

### Integration Tests (requires ODBC connection)

```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo test --test integration_tests -- --ignored
```

### Run All Tests

```bash
cargo test --all-features
```

---

## Troubleshooting

For detailed troubleshooting, see [TECHNICAL_NOTES.md](TECHNICAL_NOTES.md#troubleshooting).

### Quick Fixes

- **"Driver not found"**: Check `odbcinst -q -d` and verify ODBCSYSINI
- **"Connection timeout"**: Use `.with_connection_timeout(60)`
- **"Query not pushed down"**: Check `df.explain(false, false)?` for `AbapExec` nodes
- **"Table not found"**: Verify table exists in ABAP (not a case issue - catalog auto-uppercases)

---

## Security Best Practices

### 1. Never Hardcode Credentials

```rust
// Bad
let config = AbapConnectionConfig::new(
    "Driver={HDBODBC};User=ADMIN;Pwd=password123;...".to_string()
);

// Good - use environment variables
use std::env;
let connection_string = env::var("ABAP_ODBC_CONNECTION_STRING")?;
let config = AbapConnectionConfig::new(connection_string);
```

### 2. Enable TLS/SSL

```
Driver={HDBODBC};
Host=your-host.com;
Port=443;
encrypt=true;
sslValidateCertificate=true;
...
```

### 3. Set Query Timeouts

```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_query_timeout(300); // 5 minutes max
```

### 4. Use Read-Only Access

Configure SAP user with read-only privileges for the ABAP SQL service.

---

## Next Steps

- **Features:** See [FEATURES.md](FEATURES.md) for complete feature list
- **Technical Details:** See [TECHNICAL_NOTES.md](TECHNICAL_NOTES.md) for ODBC 3.5, case sensitivity, limitations
- **Examples:** Explore `examples/` directory
- **API Docs:** Run `cargo doc --open`
- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md)

---

**Need Help?**
- GitHub Issues: https://github.com/sat-infotech/datafusion-abap-sql/issues
- Documentation: https://docs.rs/datafusion-abap-sql
