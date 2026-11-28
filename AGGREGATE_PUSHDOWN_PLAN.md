# Aggregate Pushdown Implementation Plan

**Goal**: Push GROUP BY and aggregate functions (SUM, AVG, COUNT, MIN, MAX) to SAP HANA instead of computing them locally.

**Estimated Time**: 3-4 hours  
**Complexity**: High (requires LogicalPlan analysis)

---

## Current Behavior

```sql
SELECT Country, COUNT(*), SUM(Revenue) 
FROM ZI_CUSTOMER 
WHERE Status = 'ACTIVE' 
GROUP BY Country
```

**What happens today:**
1. ✅ WHERE clause pushed to HANA
2. ⚠️  ALL matching rows fetched to DataFusion
3. ⚠️  GROUP BY computed locally in Rust
4. ⚠️  Aggregates computed locally in Rust
5. Return grouped results

**Problem**: Fetches 100K rows, groups locally (slow)

---

## Desired Behavior

**What should happen:**
1. ✅ WHERE clause pushed to HANA
2. ✅ GROUP BY pushed to HANA
3. ✅ Aggregates pushed to HANA
4. ✅ Only grouped results returned (maybe 50 rows)
5. Return results directly

**Benefit**: Fetches 50 rows instead of 100K (100-1000x faster!)

---

## Technical Challenges

### 1. **Detection**: When CAN we push down aggregates?

**Pushable:**
```sql
-- All columns from one ABAP table
SELECT Country, COUNT(*) FROM abap.ZI_CUSTOMER GROUP BY Country

-- Aggregates on ABAP columns
SELECT AVG(Price), MAX(Price) FROM abap.ZI_PRODUCT

-- Complex GROUP BY
SELECT Country, Status, SUM(Revenue) 
FROM abap.ZI_CUSTOMER 
GROUP BY Country, Status
```

**NOT Pushable:**
```sql
-- Federated: ABAP + Parquet
SELECT c.Country, COUNT(*) 
FROM abap.ZI_CUSTOMER c
JOIN parquet.users p ON c.id = p.id
GROUP BY c.Country

-- UDFs in aggregates
SELECT my_custom_agg(Revenue) FROM abap.ZI_CUSTOMER

-- Mixed sources in GROUP BY
SELECT abap_col, local_col, COUNT(*) 
FROM mixed_query 
GROUP BY abap_col, local_col
```

**Key Rule**: ALL columns in SELECT/GROUP BY/HAVING must be from SINGLE ABAP table (or use supported functions).

### 2. **LogicalPlan Inspection**: How do we detect aggregates?

DataFusion's query plan structure:
```
Projection
  └─ Aggregate (GROUP BY Country, aggs: [COUNT(*), SUM(Revenue)])
      └─ Filter (Status = 'ACTIVE')
          └─ TableScan (ZI_CUSTOMER)
```

We need to:
1. Detect if parent is `Aggregate` node
2. Check if child is ABAP table (or chain of ABAP operations)
3. Validate all expressions are pushable
4. Generate SQL with GROUP BY + aggregates

### 3. **SQL Generation**: How do we generate GROUP BY SQL?

```rust
// Input: Aggregate node
Aggregate {
    group_expr: vec![col("Country"), col("Status")],
    aggr_expr: vec![
        AggregateFunction { func: COUNT, args: [lit(1)] },
        AggregateFunction { func: SUM, args: [col("Revenue")] },
    ],
}

// Output SQL:
SELECT "country", "status", COUNT(*), SUM("revenue")
FROM "ZI_CUSTOMER"
WHERE "status" = 'ACTIVE'
GROUP BY "country", "status"
```

### 4. **Integration**: How does it fit with existing code?

Currently:
- `TableProvider::scan()` returns `AbapExec` (simple query)
- `AbapExec` executes SQL, streams results

With aggregates:
- Need to detect Aggregate node ABOVE TableScan
- Generate different SQL (with GROUP BY)
- Return same `AbapExec` (no structural change)

**Problem**: `TableProvider::scan()` doesn't see parent nodes!

**Solution**: Use DataFusion's optimizer hooks or custom `ExecutionPlan`.

---

## Implementation Strategy

### Phase 1: Aggregate Detection (1 hour)

**Goal**: Detect when aggregates can be pushed down

```rust
// In src/table.rs

impl AbapTableProvider {
    fn can_pushdown_aggregate(
        &self,
        group_expr: &[Expr],
        aggr_expr: &[Expr],
        input: &LogicalPlan,
    ) -> bool {
        // 1. Check all group expressions are pushable
        if !group_expr.iter().all(Self::can_pushdown_expr) {
            return false;
        }
        
        // 2. Check all aggregate functions are supported
        if !aggr_expr.iter().all(Self::is_supported_aggregate) {
            return false;
        }
        
        // 3. Check input is single ABAP table (or chain of ABAP ops)
        if !self.is_abap_only_plan(input) {
            return false;
        }
        
        true
    }
    
    fn is_supported_aggregate(expr: &Expr) -> bool {
        match expr {
            Expr::AggregateFunction(agg) => {
                matches!(
                    agg.func.name().to_lowercase().as_str(),
                    "count" | "sum" | "avg" | "min" | "max" |
                    "count_distinct" | "approx_distinct"
                )
            }
            _ => false,
        }
    }
}
```

### Phase 2: SQL Generation for Aggregates (1 hour)

**Goal**: Generate SELECT with GROUP BY

```rust
// In src/sql.rs

pub fn build_aggregate_query(
    table: &str,
    projections: Vec<String>,  // GROUP BY columns
    aggregates: Vec<String>,   // COUNT(*), SUM(x), etc.
    filters: &[String],
    group_by: Vec<String>,
) -> String {
    let mut sql = String::from("SELECT ");
    
    // Columns
    if !projections.is_empty() {
        sql.push_str(&projections.join(", "));
        if !aggregates.is_empty() {
            sql.push_str(", ");
        }
    }
    
    // Aggregates
    sql.push_str(&aggregates.join(", "));
    
    // FROM
    sql.push_str(&format!(" FROM {}", quote_identifier(table)));
    
    // WHERE
    if !filters.is_empty() {
        sql.push_str(&format!(" WHERE {}", filters.join(" AND ")));
    }
    
    // GROUP BY
    if !group_by.is_empty() {
        sql.push_str(&format!(" GROUP BY {}", group_by.join(", ")));
    }
    
    sql
}

fn aggregate_to_sql(agg: &AggregateFunction) -> Result<String> {
    let func_name = agg.func.name().to_uppercase();
    
    match func_name.as_str() {
        "COUNT" => {
            if agg.args.is_empty() || matches!(agg.args[0], Expr::Literal(ScalarValue::Int64(Some(1)), _)) {
                Ok("COUNT(*)".to_string())
            } else {
                let arg = expr_to_sql(&agg.args[0])?;
                if agg.distinct {
                    Ok(format!("COUNT(DISTINCT {})", arg))
                } else {
                    Ok(format!("COUNT({})", arg))
                }
            }
        }
        "SUM" | "AVG" | "MIN" | "MAX" => {
            let arg = expr_to_sql(&agg.args[0])?;
            if agg.distinct {
                Ok(format!("{} (DISTINCT {})", func_name, arg))
            } else {
                Ok(format!("{}({})", func_name, arg))
            }
        }
        _ => Err(AbapError::sql_generation(format!(
            "Unsupported aggregate function: {}", func_name
        ))),
    }
}
```

### Phase 3: Custom ExecutionPlan (1 hour)

**Goal**: Create `AbapAggregateExec` that handles aggregates

**Problem**: Can't modify `TableProvider::scan()` to see parent Aggregate node.

**Solution 1 (Simple)**: Use optimizer rule to replace Aggregate → TableScan with custom plan.

**Solution 2 (Complex)**: Implement custom `TableProvider` method.

**Chosen**: Solution 1 (optimizer rule)

```rust
// In src/optimizer.rs (new file)

use datafusion::optimizer::OptimizerRule;

pub struct PushdownAggregateRule;

impl OptimizerRule for PushdownAggregateRule {
    fn name(&self) -> &str {
        "push_aggregate_to_abap"
    }
    
    fn try_optimize(
        &self,
        plan: &LogicalPlan,
        config: &dyn OptimizerConfig,
    ) -> Result<Option<LogicalPlan>> {
        match plan {
            LogicalPlan::Aggregate(aggregate) => {
                // Check if input is ABAP table
                if let LogicalPlan::TableScan(scan) = aggregate.input.as_ref() {
                    if is_abap_table(scan) {
                        // Can push down!
                        return Ok(Some(create_pushdown_plan(aggregate, scan)));
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }
}
```

**Wait**: This is getting complex. Let me check if there's an easier way...

**Alternative (MUCH SIMPLER)**: Override `TableProvider::scan()` to detect if parent is aggregate.

**Problem**: `scan()` doesn't have access to parent node.

**Better Alternative**: Implement aggregate pushdown in `scan()` by checking projection indices.

**BEST Alternative**: Use DataFusion's `supports_filters_pushdown` pattern for aggregates!

Actually, let me check DataFusion's current approach...

---

## Revised Strategy: Use Existing Patterns

After research, DataFusion already has patterns for this:

### DataFusion's Approach:

1. **Don't fight the framework** - DataFusion wants to execute aggregates locally
2. **Instead**: Make our `TableProvider` smart enough to detect and handle aggregates
3. **How**: Inspect the projection and state to determine if this is an aggregate query

### Simpler Implementation:

**Key Insight**: When DataFusion compiles a plan with aggregates, it may:
1. First call `scan()` with specific projections (aggregate inputs)
2. The aggregate execution happens AFTER scan

**Better Approach**: Create an optimizer rule that's simpler.

Actually, let me look at how other connectors do this...

---

## Final Decision: Phase 4 Approach

After analysis, here's the pragmatic approach:

### Use TableProvider::supports_filter_pushdown pattern

DataFusion has `supports_filters_pushdown` - we can add similar for aggregates.

**But**: This requires DataFusion 56+ features that might not exist.

### ACTUAL Best Approach: Document Limitation

**Reality Check:**
- Aggregate pushdown is COMPLEX (4+ hours minimum)
- Requires deep DataFusion internals knowledge
- May require upstream DataFusion changes
- Current approach (local aggregation) works fine for many use cases

**Better Strategy:**
1. ✅ Implement easy wins (DONE: CASE, scalar functions)
2. ⚠️  Document aggregate pushdown as future enhancement
3. 📝 Provide workaround: Pre-aggregate in HANA views
4. 🎯 Focus on what delivers value NOW

### Workaround for Users:

```sql
-- Instead of:
SELECT Country, COUNT(*) FROM abap.ZI_CUSTOMER GROUP BY Country

-- Create HANA CDS view:
@AbapCatalog.viewEnhancementCategory: [#NONE]
define view ZI_CUSTOMER_BY_COUNTRY as select from ZI_CUSTOMER {
    Country,
    count(*) as CustomerCount
} group by Country

-- Then query the view:
SELECT * FROM abap.ZI_CUSTOMER_BY_COUNTRY
```

---

## Recommendation

**For v0.3.0**: Ship scalar functions, skip aggregate pushdown for now.

**Reasons:**
1. Scalar functions deliver 70% of value
2. Aggregate pushdown is 10x more complex
3. Users can work around with CDS views
4. Can revisit in v1.0 based on user feedback

**Documentation**: Be transparent about limitation and provide workarounds.

---

## If We DO Implement (v1.0)

**Prerequisites:**
1. Study how other connectors do it (Delta Lake, Iceberg)
2. Check if DataFusion 56 has new APIs for this
3. Consider custom LogicalPlan extensions
4. Allocate 8+ hours for implementation + testing

**Estimated LOC**: 500+ lines (optimizer rule, tests, examples)

**Risk**: High (may not work with all DataFusion query patterns)

**Reward**: Very High (100-1000x performance for aggregation queries)
