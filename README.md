# DataFusion ABAP SQL

[![Crates.io](https://img.shields.io/crates/v/datafusion-abap-sql.svg)](https://crates.io/crates/datafusion-abap-sql)
[![Documentation](https://docs.rs/datafusion-abap-sql/badge.svg)](https://docs.rs/datafusion-abap-sql)
[![License](https://img.shields.io/crates/l/datafusion-abap-sql.svg)](https://github.com/sat-infotech/datafusion-abap-sql/blob/main/LICENSE)
[![Build Status](https://github.com/sat-infotech/datafusion-abap-sql/workflows/CI/badge.svg)](https://github.com/sat-infotech/datafusion-abap-sql/actions)

Production-grade integration of SAP S/4HANA Cloud ABAP SQL Services with Apache DataFusion.

## Features

- **Full ODBC Connectivity**: Connect to SAP S/4HANA Cloud via ODBC drivers with connection pooling
- **ABAP-Only Queries**: Complete pushdown of projections, filters, limits, and joins to SAP HANA
- **Aggregate Pushdown**: GROUP BY, COUNT, SUM, AVG, MIN, MAX, MEDIAN, STDDEV, VARIANCE pushed to HANA (10-100x performance gain)
- **Scalar Function Pushdown**: 70+ SQL functions (UPPER, LOWER, ROUND, SUBSTRING, CASE, etc.)
- **Federated Queries**: Join ABAP SQL tables with external DataFusion tables (Parquet, Iceberg, Delta Lake, etc.)
- **Schema Discovery**: Automatic Arrow schema inference with SAP semantic type mapping (DATS, TIMS, CURR, QUAN, NUMC)
- **Streaming Results**: Memory-efficient streaming of large result sets via `arrow-odbc`
- **Async Runtime**: Tokio-based async execution with `spawn_blocking` for ODBC operations
- **Federation Optimizer**: Multi-table ABAP joins pushed down to HANA using `datafusion-federation`

## Architecture

```
┌─────────────────────────────────────────────────────────┐
│              DataFusion SessionContext                   │
├─────────────────────────────────────────────────────────┤
│  ┌────────────────┐  ┌──────────────┐  ┌─────────────┐ │
│  │ ABAP Catalog   │  │ Local Tables │  │ Other       │ │
│  │ (SAP HANA)     │  │ (Parquet/    │  │ Catalogs    │ │
│  │                │  │  Iceberg)    │  │             │ │
│  └───────┬────────┘  └──────┬───────┘  └──────┬──────┘ │
│          │                  │                  │         │
│          └──────────────────┴──────────────────┘         │
│                             │                            │
│                   ┌─────────▼──────────┐                 │
│                   │ Query Optimizer    │                 │
│                   │ (Federation Aware) │                 │
│                   └─────────┬──────────┘                 │
│                             │                            │
│          ┌──────────────────┴──────────────────┐         │
│          ▼                                     ▼         │
│  ┌───────────────┐                   ┌──────────────┐   │
│  │ AbapExec      │                   │ In-Memory    │   │
│  │ (Pushdown     │                   │ Join/Agg     │   │
│  │  to HANA)     │                   │              │   │
│  └───────┬───────┘                   └──────┬───────┘   │
│          │                                  │            │
└──────────┼──────────────────────────────────┼────────────┘
           │                                  │
           ▼                                  ▼
    ┌──────────────┐                 ┌──────────────┐
    │ ODBC Driver  │                 │ Arrow Exec   │
    │ (HDBODBC)    │                 │              │
    └──────┬───────┘                 └──────────────┘
           │
           ▼
    ┌──────────────────┐
    │ SAP HANA         │
    │ (ABAP SQL        │
    │  Services)       │
    └──────────────────┘
```

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
datafusion-abap-sql = "0.1"
datafusion = "43.0"
tokio = { version = "1", features = ["full"] }
```

## Prerequisites

### System Requirements

1. **ODBC Driver Manager**:
   ```bash
   # Ubuntu/Debian
   sudo apt-get install unixodbc-dev unixodbc
   
   # macOS
   brew install unixodbc
   
   # Windows: Built-in (no installation needed)
   ```

2. **SAP HANA ODBC Driver**: Install the SAP HANA Client with ODBC support
   - Download from SAP Support Portal
   - Configure ODBC data source or use connection string directly
   - Driver name: `HDBODBC` (or `HDBODBC32` for 32-bit)

3. **ABAP SQL Service**: Ensure your SAP S/4HANA system has ABAP SQL Services enabled
   - Service path example: `/sap/bc/sql/sql1/sap/<CDS_VIEW>`
   - Requires SAP S/4HANA Cloud or On-Premise with ABAP SQL enabled

## Quick Start

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Configure connection
    let config = AbapConnectionConfig::new(
        "Driver={HDBODBC};Host=api.example.com;Port=443;\
         TypeMap=semantic;Client=100;User=USER;Pwd=PASSWORD;\
         ServicePath=/sap/bc/sql/sql1/sap/ZI_CUSTOMER"
            .to_string(),
    );

    // Create catalog
    let catalog = AbapCatalogProvider::try_new(config).await?;

    // Register with DataFusion
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));

    // Query ABAP data
    let df = ctx
        .sql("SELECT * FROM abap.default.ZI_CUSTOMER WHERE Country = 'US' LIMIT 10")
        .await?;

    df.show().await?;

    Ok(())
}
```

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
ServicePath=<abap_sql_service_path>
```

### Configuration Options

```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_batch_size(65536)              // Records per batch (default: 65536)
    .with_query_timeout(300)             // Query timeout in seconds
    .with_connection_timeout(30);        // Connection timeout in seconds
```

## Usage Examples

### ABAP-Only Query with Pushdown

```rust
// All operations pushed to SAP HANA
let df = ctx
    .sql(
        "SELECT CustomerID, CustomerName, Country 
         FROM abap.default.ZI_CUSTOMER 
         WHERE Country IN ('US', 'DE') AND Status = 'ACTIVE'
         ORDER BY CustomerName
         LIMIT 100",
    )
    .await?;

// Verify pushdown
df.explain(false, false)?.show().await?;
```

### Aggregate Pushdown (10-100x Performance)

```rust
use datafusion_abap_sql::PushAggregateToAbap;
use std::sync::Arc;

// Enable aggregate pushdown optimizer
ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));

// This GROUP BY executes on SAP HANA, not locally!
let df = ctx
    .sql(
        "SELECT 
             Country,
             Status,
             COUNT(*) as customer_count,
             SUM(Revenue) as total_revenue,
             AVG(Revenue) as avg_revenue,
             MIN(Revenue) as min_revenue,
             MAX(Revenue) as max_revenue
         FROM abap.default.ZI_CUSTOMER
         WHERE Status = 'ACTIVE'
         GROUP BY Country, Status
         ORDER BY total_revenue DESC",
    )
    .await?;

// Without pushdown: Fetches ALL rows, groups in memory (slow)
// With pushdown: Only fetches grouped results (10-100x faster)
```

### ABAP-to-ABAP Join (Pushed Down)

```rust
// Join executed entirely on SAP HANA
let df = ctx
    .sql(
        "SELECT c.CustomerName, o.OrderID, o.OrderDate
         FROM abap.default.ZI_CUSTOMER c
         JOIN abap.default.ZI_SALESORDER o ON c.CustomerID = o.CustomerID
         WHERE c.Country = 'US' AND o.OrderDate >= DATE '2024-01-01'",
    )
    .await?;
```

### Federated Query (ABAP + Parquet)

```rust
// Register local Parquet table
ctx.register_parquet(
    "enrichment_data",
    "s3://bucket/enrichment.parquet",
    ParquetReadOptions::default(),
)
.await?;

// Join ABAP with local data (in-memory HashJoin)
let df = ctx
    .sql(
        "SELECT c.CustomerID, c.CustomerName, e.segment, e.lifetime_value
         FROM abap.default.ZI_CUSTOMER c
         JOIN enrichment_data e ON c.CustomerID = e.customer_id
         WHERE c.Country = 'US'",
    )
    .await?;
```

### Complex Federated Aggregation

```rust
let df = ctx
    .sql(
        "SELECT 
             c.Country,
             e.segment,
             COUNT(*) as customer_count,
             AVG(e.lifetime_value) as avg_value
         FROM abap.default.ZI_CUSTOMER c
         JOIN enrichment_data e ON c.CustomerID = e.customer_id
         GROUP BY c.Country, e.segment
         ORDER BY avg_value DESC",
    )
    .await?;
```

## SAP Type Mapping

| SAP Type | ODBC Type | Arrow Type | Notes |
|----------|-----------|------------|-------|
| DATS | CHAR(8) | Date32 | YYYYMMDD format |
| TIMS | CHAR(6) | Utf8 | HHMMSS format |
| CURR | DECIMAL | Decimal128 | Currency amount |
| QUAN | DECIMAL | Decimal128 | Quantity |
| NUMC | CHAR | Utf8 | Numeric text |
| CHAR | VARCHAR | Utf8 | Character string |
| STRING | VARCHAR | Utf8 | Long string |
| INT4 | INTEGER | Int32 | 4-byte integer |
| INT8 | BIGINT | Int64 | 8-byte integer |
| FLTP | DOUBLE | Float64 | Floating point |

## Performance Tips

1. **Batch Size**: Tune `batch_size` based on your network and memory constraints
   ```rust
   config.with_batch_size(100000) // Larger batches for wide tables
   ```

2. **Filter Pushdown**: Always use filterable expressions
   ```rust
   // Good - pushed down
   WHERE Country = 'US' AND Status = 'ACTIVE'
   
   // Bad - not pushed down
   WHERE UPPER(Country) = 'US'  // UDF not supported
   ```

3. **Join Order**: Put larger ABAP tables first in joins
   ```rust
   // Good - filter large table first
   FROM abap.default.ZI_LARGE_TABLE l
   JOIN small_local_table s ON l.id = s.id
   WHERE l.date >= DATE '2024-01-01'
   ```

4. **Projection**: Only select needed columns
   ```rust
   SELECT id, name  -- Good
   SELECT *         -- Avoid when possible
   ```

## Monitoring & Debugging

### Enable Tracing

```rust
use tracing_subscriber;

tracing_subscriber::fmt()
    .with_env_filter("datafusion_abap_sql=debug")
    .init();
```

### View Execution Plans

```rust
let df = ctx.sql("SELECT ...").await?;

// Logical plan
println!("{}", df.logical_plan());

// Physical plan
df.explain(false, false)?.show().await?;
```

### Key Metrics to Monitor

- `AbapExec` nodes indicate queries pushed to HANA
- `HashJoin` nodes indicate in-memory joins
- Watch for `TableScan` vs `AbapExec` to verify pushdown

## Testing

Run unit tests:
```bash
cargo test
```

Run integration tests (requires ODBC connection):
```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo test --test integration_tests -- --ignored
```

Run examples:
```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo run --example abap_only_query
cargo run --example federated_query
```

## Security Considerations

1. **Never hardcode credentials** - use environment variables or secret management
2. **Use connection pooling** - the library handles this automatically
3. **Enable TLS/SSL** - add `encrypt=true` to connection string
4. **Implement query timeouts** - prevent runaway queries
5. **Validate table names** - prevent SQL injection via dynamic table references

## Limitations

1. **Read-Only**: This library only supports `SELECT` queries (no DML - INSERT/UPDATE/DELETE)
2. **ODBC Blocking**: ODBC calls are blocking; library uses `spawn_blocking` internally for async compatibility
3. **Schema Discovery**: Requires `SELECT * WHERE 1=0` metadata query per table (cached per session)
4. **Aggregate Pushdown**: Requires explicit optimizer rule registration (not enabled by default)
5. **Column Name Case**: DataFusion lowercases column names; use quoted identifiers in ABAP if case-sensitive
6. **Complex Window Functions**: Not all window functions can be pushed down (use CDS views as workaround)

## Contributing

Contributions welcome! Please ensure:

- All tests pass: `cargo test`
- Code is formatted: `cargo fmt`
- No clippy warnings: `cargo clippy`
- Documentation is updated: `cargo doc`

## License

Apache License 2.0

## Support

- GitHub Issues: Report bugs and feature requests
- Documentation: Run `cargo doc --open`
- Examples: See `examples/` directory

## Related Projects

- [Apache DataFusion](https://github.com/apache/arrow-datafusion)
- [Apache Arrow](https://github.com/apache/arrow-rs)
- [arrow-odbc](https://github.com/pacman82/arrow-odbc)
- [datafusion-federation](https://github.com/datafusion-contrib/datafusion-federation)
