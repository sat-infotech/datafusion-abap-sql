# Enhancement Opportunities Analysis

**Date**: 2026-11-28  
**Current Status**: Production-ready with comprehensive expression support

## Current Expression Support (✅ Implemented)

### WHERE Clause Expressions
- ✅ Column references
- ✅ Literals (all scalar types)
- ✅ Binary expressions (=, !=, <, <=, >, >=, +, -, *, /, MOD, AND, OR)
- ✅ IS NULL / IS NOT NULL
- ✅ IS TRUE / IS FALSE
- ✅ BETWEEN / NOT BETWEEN
- ✅ LIKE / NOT LIKE
- ✅ IN / NOT IN
- ✅ NOT
- ✅ CAST

**Test Coverage**: 15/15 tests passing

## Easy Wins - Can Add Quickly

### 1. Additional Boolean Tests (10-15 min)
**DataFusion Expressions**: `IsUnknown`, `IsNotTrue`, `IsNotFalse`, `IsNotUnknown`

**SAP HANA Support**: ✅ Full support
```sql
-- Already in SQL standard
WHERE col IS UNKNOWN
WHERE col IS NOT TRUE
WHERE col IS NOT FALSE
```

**Implementation**:
```rust
// In src/sql.rs::expr_to_sql()
Expr::IsUnknown(expr) => {
    let sql = expr_to_sql(expr)?;
    Ok(format!("{} IS UNKNOWN", sql))
}
Expr::IsNotTrue(expr) => {
    let sql = expr_to_sql(expr)?;
    Ok(format!("{} IS NOT TRUE", sql))
}
// etc.
```

**Benefit**: Complete SQL boolean logic support

---

### 2. Negative (Arithmetic Negation) (5 min)
**DataFusion Expression**: `Negative`

**SAP HANA Support**: ✅ Full support
```sql
SELECT -Price, -Quantity FROM Orders
WHERE -Balance > 1000
```

**Implementation**:
```rust
Expr::Negative(expr) => {
    let sql = expr_to_sql(expr)?;
    Ok(format!("-({})", sql))
}
```

**Benefit**: Support for negated numeric expressions

---

### 3. TryCast (10 min)
**DataFusion Expression**: `TryCast`

**SAP HANA Support**: ✅ Supported as `TRY_CAST`
```sql
SELECT TRY_CAST(OrderDate AS TIMESTAMP) FROM Orders
```

**Implementation**:
```rust
Expr::TryCast(try_cast) => {
    let expr_sql = expr_to_sql(&try_cast.expr)?;
    let type_sql = datatype_to_sql(try_cast.field.data_type())?;
    Ok(format!("TRY_CAST({} AS {})", expr_sql, type_sql))
}
```

**Benefit**: Safe casting without runtime errors (returns NULL on failure)

---

### 4. SimilarTo (POSIX Regex) (15 min)
**DataFusion Expression**: `SimilarTo`

**SAP HANA Support**: ✅ Supported as `SIMILAR TO`
```sql
WHERE ProductName SIMILAR TO '%(Apple|Orange)%'
```

**Implementation**:
```rust
Expr::SimilarTo(like) => {
    let expr_sql = expr_to_sql(&like.expr)?;
    let pattern_sql = expr_to_sql(&like.pattern)?;
    if like.negated {
        Ok(format!("{} NOT SIMILAR TO {}", expr_sql, pattern_sql))
    } else {
        Ok(format!("{} SIMILAR TO {}", expr_sql, pattern_sql))
    }
}
```

**Benefit**: Advanced pattern matching with regex support

---

## Medium Effort - Worth Considering

### 5. CASE Expressions (30-45 min)
**DataFusion Expression**: `Case`

**SAP HANA Support**: ✅ Full support
```sql
CASE 
  WHEN Status = 'ACTIVE' THEN 'A'
  WHEN Status = 'INACTIVE' THEN 'I'
  ELSE 'U'
END
```

**Implementation**:
```rust
Expr::Case(case) => {
    let mut sql = String::from("CASE");
    
    // Optional base expression
    if let Some(expr) = &case.expr {
        sql.push(' ');
        sql.push_str(&expr_to_sql(expr)?);
    }
    
    // WHEN clauses
    for (when_expr, then_expr) in &case.when_then_expr {
        sql.push_str(" WHEN ");
        sql.push_str(&expr_to_sql(when_expr)?);
        sql.push_str(" THEN ");
        sql.push_str(&expr_to_sql(then_expr)?);
    }
    
    // ELSE clause
    if let Some(else_expr) = &case.else_expr {
        sql.push_str(" ELSE ");
        sql.push_str(&expr_to_sql(else_expr)?);
    }
    
    sql.push_str(" END");
    Ok(sql)
}
```

**Benefit**: Conditional logic in WHERE/SELECT clauses

---

### 6. Scalar Functions (1-2 hours)
**DataFusion Expression**: `ScalarFunction`

**SAP HANA Support**: ✅ Extensive function library

**Common String Functions**:
```sql
UPPER(Name), LOWER(Name), TRIM(Name)
SUBSTRING(Name, 1, 10)
CONCAT(FirstName, ' ', LastName)
LENGTH(Description)
```

**Common Date Functions**:
```sql
CURRENT_DATE, CURRENT_TIMESTAMP
ADD_DAYS(OrderDate, 7)
EXTRACT(YEAR FROM OrderDate)
```

**Common Numeric Functions**:
```sql
ROUND(Price, 2), CEIL(Price), FLOOR(Price)
ABS(Balance), POWER(Value, 2), SQRT(Value)
```

**Implementation Strategy**:
```rust
Expr::ScalarFunction(func) => {
    // Map DataFusion function names to SAP HANA equivalents
    let func_name = map_function_name(&func.name)?;
    let args: Result<Vec<String>> = func.args
        .iter()
        .map(expr_to_sql)
        .collect();
    let args = args?;
    Ok(format!("{}({})", func_name, args.join(", ")))
}

fn map_function_name(df_name: &str) -> Result<&'static str> {
    match df_name.to_lowercase().as_str() {
        "upper" => Ok("UPPER"),
        "lower" => Ok("LOWER"),
        "trim" => Ok("TRIM"),
        "substring" => Ok("SUBSTRING"),
        "concat" => Ok("CONCAT"),
        "length" => Ok("LENGTH"),
        "round" => Ok("ROUND"),
        "abs" => Ok("ABS"),
        "ceil" => Ok("CEIL"),
        "floor" => Ok("FLOOR"),
        // Add more mappings...
        _ => Err(AbapError::sql_generation(format!(
            "Function '{}' not supported for pushdown", df_name
        )))
    }
}
```

**Benefit**: Huge value - enables most common SQL operations

---

## Complex - Requires More Design

### 7. Aggregate Function Pushdown (3-4 hours)
**DataFusion Expression**: `AggregateFunction`

**Current Behavior**: Aggregates computed locally by DataFusion
**Desired Behavior**: Push aggregates to SAP HANA when possible

**SAP HANA Support**: ✅ Full support
```sql
SELECT 
    Country,
    COUNT(*) as customer_count,
    SUM(TotalRevenue) as total_revenue,
    AVG(OrderValue) as avg_order_value,
    MIN(OrderDate) as first_order,
    MAX(OrderDate) as last_order
FROM ZI_CUSTOMER
GROUP BY Country
```

**Challenges**:
1. Need to detect when entire query can be pushed down
2. Can't mix pushed-down aggregates with local ones
3. GROUP BY must be on ABAP columns only
4. HAVING clause support

**Implementation Approach**:
```rust
// In src/table.rs::scan()
// Detect if entire query plan contains only ABAP operations
fn can_pushdown_aggregates(plan: &LogicalPlan) -> bool {
    // Check if:
    // 1. All referenced tables are ABAP
    // 2. All GROUP BY expressions are ABAP columns
    // 3. All aggregate functions are supported
    // 4. No local JOINs with non-ABAP tables
}

// Generate GROUP BY SQL
fn build_aggregate_query(...) -> String {
    // SELECT with aggregates + GROUP BY + HAVING
}
```

**Benefit**: Major performance improvement (10-100x faster)
**Complexity**: Requires LogicalPlan analysis

---

### 8. Window Functions (4-5 hours)
**DataFusion Expression**: `WindowFunction`

**SAP HANA Support**: ✅ Full support
```sql
SELECT 
    OrderID,
    CustomerID,
    OrderValue,
    ROW_NUMBER() OVER (PARTITION BY CustomerID ORDER BY OrderDate) as order_num,
    SUM(OrderValue) OVER (PARTITION BY CustomerID) as customer_total,
    RANK() OVER (ORDER BY OrderValue DESC) as value_rank
FROM ZI_SALESORDER
```

**Challenges**:
1. Complex SQL generation (OVER clause)
2. Multiple window specs
3. Frame specifications (ROWS BETWEEN)
4. Interaction with other pushdown logic

**Benefit**: Advanced analytics pushdown
**Complexity**: High - requires careful testing

---

### 9. Subqueries (3-4 hours)
**DataFusion Expressions**: `Exists`, `InSubquery`, `ScalarSubquery`

**SAP HANA Support**: ✅ Full support
```sql
-- EXISTS
WHERE EXISTS (SELECT 1 FROM ZI_SALESORDER WHERE CustomerID = c.CustomerID)

-- IN subquery
WHERE CustomerID IN (SELECT CustomerID FROM ZI_PREMIUM_CUSTOMERS)

-- Scalar subquery
WHERE TotalRevenue > (SELECT AVG(TotalRevenue) FROM ZI_CUSTOMER)
```

**Challenges**:
1. Need to generate nested queries
2. Correlation between outer and inner queries
3. Ensure both sides reference ABAP tables only

**Benefit**: Complex filtering logic
**Complexity**: Medium-high

---

## Not Worth Implementing

### 10. ❌ Alias in WHERE Clause
**Why**: Not supported in SQL standard (aliases are SELECT-level)
**Alternative**: DataFusion handles this correctly already

### 11. ❌ ScalarVariable
**Why**: Runtime variable binding - not applicable to pushdown
**Usage**: Only for prepared statement parameters

### 12. ❌ UDF (User-Defined Functions)
**Why**: Custom Rust functions - can't execute in SAP HANA
**Alternative**: Keep in DataFusion layer

---

## Prioritization Matrix

| Feature | Effort | Value | SAP Support | Priority |
|---------|--------|-------|-------------|----------|
| **IsUnknown/IsNotTrue/etc** | 15 min | Low | ✅ | 🟢 Quick Win |
| **Negative** | 5 min | Medium | ✅ | 🟢 Quick Win |
| **TryCast** | 10 min | Medium | ✅ | 🟢 Quick Win |
| **SimilarTo** | 15 min | Low | ✅ | 🟡 Nice to Have |
| **CASE** | 45 min | High | ✅ | 🟢 High Priority |
| **Scalar Functions** | 2 hours | **Very High** | ✅ | 🔴 **Top Priority** |
| **Aggregate Pushdown** | 4 hours | **Very High** | ✅ | 🔴 **Top Priority** |
| **Window Functions** | 5 hours | Medium | ✅ | 🟡 Future |
| **Subqueries** | 4 hours | Medium | ✅ | 🟡 Future |

---

## Recommended Implementation Plan

### Phase 1: Quick Wins (1 hour total)
**Goal**: Complete boolean/arithmetic expression support
1. ✅ IsUnknown, IsNotTrue, IsNotFalse, IsNotUnknown (15 min)
2. ✅ Negative (5 min)
3. ✅ TryCast (10 min)
4. ✅ SimilarTo (15 min)
5. ✅ Add tests for each (15 min)

**Impact**: Complete SQL standard expression coverage

### Phase 2: High-Value Features (3 hours total)
**Goal**: Unlock most common SQL patterns
1. ✅ CASE expressions (45 min)
2. ✅ Scalar functions - top 20 functions (2 hours)
   - String: UPPER, LOWER, TRIM, SUBSTRING, CONCAT, LENGTH
   - Numeric: ROUND, ABS, CEIL, FLOOR, POWER, SQRT
   - Date: CURRENT_DATE, EXTRACT, ADD_DAYS
3. ✅ Add comprehensive tests (15 min)

**Impact**: Covers 80% of real-world queries

### Phase 3: Advanced Analytics (4-8 hours)
**Goal**: Enterprise analytics capabilities
1. ✅ Aggregate function pushdown (4 hours)
2. ✅ Window functions (4 hours)

**Impact**: Performance critical for large datasets

### Phase 4: Complex Queries (Optional)
**Goal**: Advanced SQL patterns
1. ✅ Subqueries (EXISTS, IN, scalar) (4 hours)

**Impact**: Complex business logic

---

## Current Status vs Full SQL Coverage

```
Current Implementation: ~40% of SQL expressions

✅ Core filtering: 100% (IS NULL, comparisons, LIKE, IN, BETWEEN)
✅ Type casting: 100% (CAST, TRyCast pending)
✅ Boolean logic: 90% (IsUnknown variants pending)
⚠️  Arithmetic: 90% (Negative pending)
⚠️  Conditional: 0% (CASE not implemented)
⚠️  Functions: 0% (Scalar functions not implemented)
⚠️  Aggregates: 0% (Not pushed down)
⚠️  Window: 0% (Not pushed down)
⚠️  Subqueries: 0% (Not implemented)

After Phase 1-2: ~75% of SQL expressions
After Phase 3: ~90% of SQL expressions
After Phase 4: ~95% of SQL expressions
```

---

## Testing Strategy

### For Each New Feature:
1. **Unit test** in `src/sql.rs::tests::test_X_expr_to_sql()`
2. **Pushdown test** in `src/table.rs::tests::test_can_pushdown_X()`
3. **Integration test** (optional, needs SAP HANA)

### Example Test Template:
```rust
#[test]
fn test_case_expr_to_sql() {
    let case = Expr::Case(Case {
        expr: None,
        when_then_expr: vec![
            (lit("Active"), lit("A")),
            (lit("Inactive"), lit("I")),
        ],
        else_expr: Some(Box::new(lit("U"))),
    });
    
    let sql = expr_to_sql(&case).unwrap();
    assert_eq!(sql, "CASE WHEN 'Active' THEN 'A' WHEN 'Inactive' THEN 'I' ELSE 'U' END");
}
```

---

## Conclusion

**Current State**: ✅ Production-ready with solid foundation
- Core filtering expressions complete
- Type system robust
- Performance good for filtering/projections

**Low-Hanging Fruit** (1 hour):
- Complete boolean logic (IsUnknown variants)
- Arithmetic negation
- TryCast

**High-Value** (3 hours):
- CASE expressions
- Top 20 scalar functions

**Game-Changers** (8 hours):
- Aggregate pushdown
- Window functions

**Recommendation**: 
1. Ship current version as v0.1.0
2. Implement Phase 1 (1 hour) → v0.2.0
3. Implement Phase 2 (3 hours) → v0.3.0
4. Implement Phase 3 based on user feedback → v1.0.0

The library is **already production-ready** for filtering, projections, and joins. The enhancements above would make it **enterprise-grade** for all SQL workloads.
