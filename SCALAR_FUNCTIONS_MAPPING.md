# Scalar Function Mapping: DataFusion → SAP HANA

This document maps DataFusion scalar function names to SAP HANA SQL function names.

## String Functions

| DataFusion | SAP HANA | Notes |
|------------|----------|-------|
| `upper` | `UPPER` | ✅ Direct mapping |
| `lower` | `LOWER` | ✅ Direct mapping |
| `trim` | `TRIM` | ✅ Direct mapping |
| `ltrim` | `LTRIM` | ✅ Direct mapping |
| `rtrim` | `RTRIM` | ✅ Direct mapping |
| `length` | `LENGTH` | ✅ Direct mapping |
| `char_length` | `LENGTH` | Map to LENGTH |
| `character_length` | `LENGTH` | Map to LENGTH |
| `substring` | `SUBSTRING` | ✅ Direct mapping |
| `substr` | `SUBSTRING` | Map to SUBSTRING |
| `concat` | `CONCAT` | ✅ Direct mapping |
| `concat_ws` | `CONCAT_WS` | ✅ Direct mapping (with separator) |
| `replace` | `REPLACE` | ✅ Direct mapping |
| `left` | `LEFT` | ✅ Direct mapping |
| `right` | `RIGHT` | ✅ Direct mapping |
| `lpad` | `LPAD` | ✅ Direct mapping |
| `rpad` | `RPAD` | ✅ Direct mapping |
| `position` | `LOCATE` | Use LOCATE in SAP HANA |
| `strpos` | `LOCATE` | Use LOCATE in SAP HANA |

## Numeric Functions

| DataFusion | SAP HANA | Notes |
|------------|----------|-------|
| `abs` | `ABS` | ✅ Direct mapping |
| `ceil` | `CEIL` | ✅ Direct mapping |
| `floor` | `FLOOR` | ✅ Direct mapping |
| `round` | `ROUND` | ✅ Direct mapping |
| `trunc` | `TRUNC` | ✅ Direct mapping |
| `power` | `POWER` | ✅ Direct mapping |
| `pow` | `POWER` | Map to POWER |
| `sqrt` | `SQRT` | ✅ Direct mapping |
| `exp` | `EXP` | ✅ Direct mapping |
| `ln` | `LN` | ✅ Direct mapping |
| `log` | `LOG` | ✅ Direct mapping |
| `log10` | `LOG10` | ✅ Direct mapping |
| `sign` | `SIGN` | ✅ Direct mapping |
| `mod` | `MOD` | ✅ Direct mapping |

## Date/Time Functions

| DataFusion | SAP HANA | Notes |
|------------|----------|-------|
| `current_date` | `CURRENT_DATE` | ✅ Direct mapping |
| `current_time` | `CURRENT_TIME` | ✅ Direct mapping |
| `current_timestamp` | `CURRENT_TIMESTAMP` | ✅ Direct mapping |
| `now` | `CURRENT_TIMESTAMP` | Map to CURRENT_TIMESTAMP |
| `extract` | `EXTRACT` | ✅ Direct mapping |
| `date_part` | `EXTRACT` | Map to EXTRACT |
| `year` | `YEAR` | ✅ Direct mapping |
| `month` | `MONTH` | ✅ Direct mapping |
| `day` | `DAY` | ✅ Direct mapping |
| `hour` | `HOUR` | ✅ Direct mapping |
| `minute` | `MINUTE` | ✅ Direct mapping |
| `second` | `SECOND` | ✅ Direct mapping |
| `date_trunc` | `DATE_TRUNC` | ✅ Direct mapping (HANA 2.0 SP04+) |
| `add_months` | `ADD_MONTHS` | ✅ Direct mapping |

## Conditional Functions

| DataFusion | SAP HANA | Notes |
|------------|----------|-------|
| `coalesce` | `COALESCE` | ✅ Direct mapping |
| `nullif` | `NULLIF` | ✅ Direct mapping |
| `ifnull` | `IFNULL` | ✅ Direct mapping |
| `nvl` | `IFNULL` | Map to IFNULL |
| `nvl2` | Custom | Requires CASE emulation |

## Type Conversion

| DataFusion | SAP HANA | Notes |
|------------|----------|-------|
| `to_char` | `TO_VARCHAR` | Use TO_VARCHAR |
| `to_date` | `TO_DATE` | ✅ Direct mapping |
| `to_timestamp` | `TO_TIMESTAMP` | ✅ Direct mapping |
| `to_number` | `TO_NUMBER` | ✅ Direct mapping |

## Priority Mapping (Top 30 Most Used)

Based on typical query patterns:

**Tier 1 (Critical - Implement First):**
1. `upper`, `lower` - Case conversion
2. `trim`, `ltrim`, `rtrim` - Whitespace handling
3. `length` - String length
4. `substring` - String extraction
5. `concat` - String concatenation
6. `coalesce` - NULL handling
7. `round`, `abs` - Numeric rounding/absolute
8. `current_date`, `current_timestamp` - Current date/time
9. `extract`, `year`, `month`, `day` - Date part extraction

**Tier 2 (High Value):**
10. `ceil`, `floor` - Numeric ceiling/floor
11. `power`, `sqrt` - Mathematical operations
12. `replace` - String replacement
13. `left`, `right` - String extraction
14. `position` / `locate` - String search
15. `nullif` - NULL comparison
16. `to_date`, `to_timestamp` - Type conversion
17. `sign` - Number sign
18. `mod` - Modulo operation

**Tier 3 (Nice to Have):**
19. `lpad`, `rpad` - String padding
20. `exp`, `ln`, `log` - Logarithmic functions
21. `hour`, `minute`, `second` - Time part extraction
22. `date_trunc` - Date truncation
23. `add_months` - Date arithmetic
24. `trunc` - Numeric truncation
25. `concat_ws` - Concat with separator
26. `to_char` / `to_varchar` - Type conversion
27. `to_number` - Type conversion
28. `ifnull` - NULL handling (alias)
29. `log10` - Base-10 logarithm
30. `char_length` - String length (alias)

## Implementation Strategy

### Phase 1: Core String Functions (20 min)
Implement: `upper`, `lower`, `trim`, `ltrim`, `rtrim`, `length`, `substring`, `concat`

### Phase 2: Core Numeric Functions (15 min)
Implement: `abs`, `round`, `ceil`, `floor`, `power`, `sqrt`, `sign`, `mod`

### Phase 3: Core Date Functions (15 min)
Implement: `current_date`, `current_timestamp`, `extract`, `year`, `month`, `day`

### Phase 4: Conditional & Conversion (15 min)
Implement: `coalesce`, `nullif`, `to_date`, `to_timestamp`

### Phase 5: Extended Functions (30 min)
Implement remaining Tier 2 and Tier 3 functions

**Total Time: ~2 hours**

## Testing Strategy

For each function:
1. Unit test: Verify SQL generation
2. Pushdown test: Verify can_pushdown_expr
3. Integration test (optional): Test with real HANA

Example:
```rust
#[test]
fn test_upper_function() {
    let expr = Expr::ScalarFunction(ScalarFunction {
        func: Arc::new(upper_udf()),
        args: vec![col("name")],
    });
    
    let sql = expr_to_sql(&expr).unwrap();
    assert_eq!(sql, "UPPER(\"name\")");
}
```
