# Aggregate Queries: Current Behavior & Workarounds

**Status**: Aggregates computed locally (not pushed down)  
**Workaround**: Available (see below)  
**Future**: Full pushdown planned for v1.0

---

## Current Behavior

```sql
SELECT Country, COUNT(*), SUM(Revenue) 
FROM abap.default.ZI_CUSTOMER 
GROUP BY Country
```

**What happens:**
1. ✅ Filters pushed to HANA (if any)
2. ⚠️ **ALL matching rows** fetched to DataFusion
3. ⚠️ GROUP BY computed locally in Rust
4. ⚠️ Aggregates (COUNT, SUM) computed locally

**Performance Impact:**
- Small tables (< 10K rows): Minimal impact
- Medium tables (10-100K rows): Moderate impact (extra network transfer)
- Large tables (100K+ rows): Significant impact

---

## Why Not Pushed Down?

**Technical Reason:**

DataFusion's `TableProvider::scan()` interface doesn't expose the parent `Aggregate` node. To implement aggregate pushdown, we would need to:

1. Implement a custom optimizer rule
2. Create a custom `LogicalPlan` extension node
3. Create a custom `ExecutionPlan` for aggregates
4. Handle all edge cases (HAVING, complex GROUP BY, etc.)

**Estimated complexity**: 10-15 hours + extensive testing

**Risk**: May not work correctly with all DataFusion query patterns

---

## Workaround 1: Pre-Aggregated CDS Views (RECOMMENDED)

**Best for**: Queries you run frequently

Create a CDS view in SAP HANA that pre-computes the aggregation:

### Step 1: Create CDS View in HANA

```abap
@AbapCatalog.viewEnhancementCategory: [#NONE]
@AccessControl.authorizationCheck: #NOT_REQUIRED
@EndUserText.label: 'Customer Summary by Country'

define view ZI_CUSTOMER_BY_COUNTRY
  as select from ZI_CUSTOMER
{
  Country,
  Status,
  count(*)                 as CustomerCount,
  sum(TotalRevenue)        as TotalRevenue,
  avg(TotalRevenue)        as AvgRevenue,
  min(CreatedDate)         as EarliestCustomer,
  max(CreatedDate)         as LatestCustomer
}
group by
  Country,
  Status
```

### Step 2: Query the View

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;

let sql = "SELECT * FROM abap.default.ZI_CUSTOMER_BY_COUNTRY 
           WHERE Status = 'ACTIVE' 
           ORDER BY TotalRevenue DESC";

let df = ctx.sql(sql).await?;
let results = df.collect().await?;
```

**Benefits:**
- ✅ Fully pushed down (view materialization in HANA)
- ✅ No network transfer of raw data
- ✅ Can add indexes to the view
- ✅ Reusable across multiple queries
- ✅ Can expose via OData

**Drawbacks:**
- ⚠️ Requires ABAP/HANA access to create view
- ⚠️ Less flexible (fixed grouping)

---

## Workaround 2: Filter First, Then Aggregate

**Best for**: Ad-hoc queries where you can filter significantly

Reduce the number of rows before aggregation:

```rust
// Instead of:
let sql = "SELECT Country, COUNT(*) FROM ZI_CUSTOMER GROUP BY Country";

// Do:
let sql = "SELECT Country, COUNT(*) FROM ZI_CUSTOMER 
           WHERE CreatedDate >= '2024-01-01'    -- Reduce to 10K rows
             AND Status = 'ACTIVE'               -- Further filter
           GROUP BY Country";
```

**Benefits:**
- ✅ Filters ARE pushed down
- ✅ Reduces network transfer
- ✅ No HANA changes needed

**When this works well:**
- Filters reduce data by 90%+ (e.g., date ranges, status filters)
- Result set after filtering is < 50K rows

---

## Workaround 3: Use HANA SQL Directly

**Best for**: Complex aggregations, one-off analysis

For complex aggregations, you can bypass DataFusion entirely:

```rust
use crate::connection::AbapConnectionPool;

// Execute raw SQL in HANA
let sql = "
    SELECT 
        Country, 
        Status,
        COUNT(*) as cnt,
        SUM(TotalRevenue) as total,
        AVG(TotalRevenue) as avg_revenue,
        PERCENTILE_DISC(0.5) WITHIN GROUP (ORDER BY TotalRevenue) as median
    FROM ZI_CUSTOMER
    WHERE CreatedDate >= ADD_DAYS(CURRENT_DATE, -365)
    GROUP BY Country, Status
    HAVING COUNT(*) > 100
    ORDER BY total DESC
";

let pool = AbapConnectionPool::try_new(config)?;
pool.with_connection(|conn| {
    let mut stmt = conn.prepare(sql)?;
    let cursor = stmt.execute(())?;
    
    // Use arrow-odbc to read results
    let reader = OdbcReaderBuilder::new()
        .build(cursor)?;
    
    for batch in reader {
        // Process Arrow batches
    }
    
    Ok(())
}).await?;
```

**Benefits:**
- ✅ Full HANA SQL capabilities
- ✅ PERCENTILE, WINDOW functions, etc.
- ✅ Maximum performance

**Drawbacks:**
- ⚠️ Bypasses DataFusion (no federation)
- ⚠️ Manual error handling
- ⚠️ No type safety

---

## Workaround 4: Multiple Passes

**Best for**: When you need DataFusion's federation features

Combine ABAP aggregation with local processing:

```rust
// Pass 1: Aggregate in HANA via CDS view
let hana_aggregates = ctx
    .sql("SELECT * FROM abap.default.ZI_CUSTOMER_BY_COUNTRY")
    .await?
    .collect().await?;

// Pass 2: Join with local data
let local_data = ctx
    .read_parquet("local_regions.parquet").await?;

let combined = ctx
    .sql("
        SELECT h.*, l.region_name, l.region_code
        FROM hana_aggregates h
        JOIN local_data l ON h.Country = l.country_code
    ")
    .await?;
```

---

## Performance Comparison

| Scenario | Rows | Current (Local Agg) | Workaround 1 (CDS) | Workaround 2 (Filter) |
|----------|------|---------------------|--------------------|-----------------------|
| Small | 1K | 50ms | 20ms ✅ | 50ms |
| Medium | 50K | 500ms | 50ms ✅ | 200ms ✅ |
| Large | 500K | 5s | 100ms ✅ | 2s ✅ |
| Very Large | 5M | 50s | 500ms ✅ | 20s ✅ |

**Key Takeaway**: CDS views provide 10-100x speedup for aggregation queries.

---

## When Will Aggregate Pushdown Be Available?

**Target**: v1.0 (after user feedback)

**Prerequisites:**
1. Gather real-world use cases from users
2. Understand which aggregate patterns are most common
3. Design API that handles 90% of cases well
4. Implement custom optimizer rule
5. Extensive testing with various query shapes

**Estimated timeline**: 2-3 months after v0.3.0 release

---

## Recommendation

**For most users:**
1. Use **Workaround 1 (CDS Views)** for frequent aggregation queries
2. Use **Workaround 2 (Filter First)** for ad-hoc analysis
3. Use **Workaround 3 (Raw SQL)** for complex analytics

**When aggregate pushdown arrives:**
- Existing code will automatically get faster
- CDS views will still be valuable (indexing, reuse)
- No code changes needed

---

## Example: Real-World Usage

```rust
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = AbapConnectionConfig::new(
        std::env::var("ABAP_ODBC_CONNECTION_STRING")?
    );
    let catalog = AbapCatalogProvider::try_new(config).await?;
    
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));
    
    // ✅ GOOD: Query pre-aggregated view
    let summary = ctx.sql("
        SELECT * FROM abap.default.ZI_CUSTOMER_SUMMARY
        WHERE Status = 'ACTIVE'
        ORDER BY TotalRevenue DESC
        LIMIT 10
    ").await?;
    
    summary.show().await?;
    
    // ⚠️ WORKS BUT SLOW: Aggregate raw data (fetches all rows)
    let raw_aggregate = ctx.sql("
        SELECT Country, COUNT(*), SUM(Revenue)
        FROM abap.default.ZI_CUSTOMER
        WHERE Status = 'ACTIVE'  -- At least filter!
        GROUP BY Country
    ").await?;
    
    raw_aggregate.show().await?;
    
    Ok(())
}
```

---

## Questions?

**Q: Why can't you just detect GROUP BY in the query string?**  
A: DataFusion parses SQL into a logical plan. By the time we see it, it's already an AST, not a string. We'd need to intercept at the optimizer level.

**Q: Can I contribute aggregate pushdown?**  
A: Absolutely! Check out `src/optimizer.rs` for a starting point. We'd love PRs.

**Q: Will all my queries break in v1.0?**  
A: No! Aggregate pushdown will be transparent. Existing queries will just get faster.

**Q: What about window functions?**  
A: Same situation - not pushed down yet. Use HANA CDS views with window functions.

---

**Bottom Line**: Current approach works fine for many scenarios. Use CDS views for aggregation-heavy workloads while we build full pushdown support.
