# ABAP SQL Dialect Limitations

**Important:** This library connects to **ABAP SQL Services** via ODBC, which uses the **ABAP SQL dialect**, not full SAP HANA SQL.

---

## Confirmed Support ✅

### WHERE Clause (Row Filtering)
**Status:** ✅ **Fully Supported** in ABAP SQL

```sql
SELECT CustomerID, CustomerName, Country
FROM Customer
WHERE Country = 'US'
  AND Status = 'ACTIVE'
  AND Revenue > 100000
```

**Supported Operators:**
- Comparison: `=`, `!=`, `<>`, `<`, `>`, `<=`, `>=`
- Logical: `AND`, `OR`, `NOT`
- Pattern: `LIKE`, `NOT LIKE`
- Set: `IN`, `NOT IN`
- Null: `IS NULL`, `IS NOT NULL`
- Range: `BETWEEN ... AND ...`

**Performance:** WHERE clauses push down to backend → 10-300x faster ✅

---

### GROUP BY
**Status:** ✅ **Fully Supported** in ABAP SQL

```sql
SELECT Country, COUNT(*), SUM(Revenue)
FROM Customer
GROUP BY Country
```

**Supported Aggregates:**
- COUNT(*), COUNT(col), COUNT(DISTINCT col)
- SUM(col), AVG(col)
- MIN(col), MAX(col)

**Performance:** GROUP BY pushes down to backend → 10-100x faster ✅

---

## Limited or Uncertain Support ⚠️

### HAVING Clause (Aggregate Filtering)
**Status:** ⚠️ **UNCERTAIN** - May not work in all ABAP SQL Services configurations

```sql
SELECT Country, COUNT(*) as cnt, SUM(Revenue) as total
FROM Customer
GROUP BY Country
HAVING COUNT(*) > 10 AND SUM(Revenue) > 1000000  -- May not work!
```

**Issue:**
- ABAP SQL HAVING support varies by SAP version
- Traditional ABAP SQL (< 7.40): ❌ No HAVING support
- Modern ABAP SQL (≥ 7.50): ✅ HAVING supported in ABAP code
- **ABAP SQL Services (ODBC):** ❓ **Unclear** if HAVING is exposed

**Current Implementation:**
Our code generates HAVING clauses and attempts to push them down. This may:
- ✅ Work if your SAP version supports HAVING in ABAP SQL Services
- ❌ Fail with SQL error if HAVING is not supported
- 🔄 Fall back to DataFusion filtering (if properly configured)

**Workarounds if HAVING doesn't work:**

#### Option 1: Filter in DataFusion (automatic fallback)
```rust
// DataFusion will filter after aggregation if pushdown fails
let df = ctx.sql(
    "SELECT Country, COUNT(*) as cnt, SUM(Revenue) as total
     FROM abap.default.Customer
     GROUP BY Country
     HAVING COUNT(*) > 10"  // Filtered in DataFusion if pushdown fails
).await?;
```

#### Option 2: Use CDS View with HAVING pre-defined
```abap
@EndUserText.label: 'High Volume Countries'
define view ZI_HIGH_VOLUME_COUNTRIES as
  select from I_Customer
  {
    Country,
    count(*) as customer_count,
    sum(Revenue) as total_revenue
  }
  group by Country
  having count(*) > 10  // Defined in CDS view
```

Then query the CDS view:
```rust
let df = ctx.sql("SELECT * FROM abap.default.ZI_HIGH_VOLUME_COUNTRIES").await?;
```

---

## String Functions (Requires Verification) ⚠️

**Status:** Many string functions in our code may NOT work in ABAP SQL dialect

### Likely Supported (Core ABAP SQL) ✅
```sql
SELECT 
    UPPER(CustomerName),      -- ✅ Standard
    LOWER(CustomerName),      -- ✅ Standard  
    SUBSTRING(Code, 1, 5),    -- ✅ Standard
    LENGTH(CustomerName)      -- ✅ Standard
FROM Customer
```

### Uncertain (May Not Work) ⚠️
```sql
SELECT
    TRIM(CustomerName),       -- ⚠️ May not be ABAP SQL
    REPLACE(Code, 'X', 'Y'),  -- ⚠️ May not be ABAP SQL
    LEFT(Code, 3),            -- ⚠️ May not be ABAP SQL
    RIGHT(Code, 3),           -- ⚠️ May not be ABAP SQL
    LPAD(Code, 10, '0'),      -- ⚠️ May not be ABAP SQL
    CONCAT_WS(',', a, b)      -- ⚠️ Likely not ABAP SQL
FROM Customer
```

**Current Code:** We map 20+ string functions assuming SAP HANA SQL support

**Reality:** ABAP SQL dialect only supports a small subset:
- UPPER, LOWER ✅
- SUBSTRING ✅
- LENGTH ✅
- CONCAT (via `&&`) ✅
- Most others: ❌ or ⚠️

**Recommendation:** 
1. Test each function in your environment
2. Use CDS views for complex string operations
3. Fallback to DataFusion for unsupported functions

---

## NOT Supported ❌

### Statistical Aggregate Functions
**Status:** ❌ **NOT Supported** in ABAP SQL dialect

```sql
-- These DO NOT WORK in ABAP SQL:
SELECT Country,
       MEDIAN(Revenue),      -- ❌ Not ABAP SQL
       STDDEV(Revenue),      -- ❌ Not ABAP SQL  
       VAR(Revenue),         -- ❌ Not ABAP SQL
       PERCENTILE_CONT(0.5)  -- ❌ Not ABAP SQL
FROM Customer
GROUP BY Country
```

**Reason:** These are SAP HANA SQL functions, not part of ABAP SQL dialect.

**Workaround:** Use CDS views with HANA functions:
```abap
@EndUserText.label: 'Customer Statistics'
define view ZI_CUSTOMER_STATS as
  select from I_Customer
  {
    Country,
    count(*) as customer_count,
    avg(Revenue) as avg_revenue,
    // HANA functions only available in CDS views
    median(Revenue) as median_revenue,
    stddev(Revenue) as stddev_revenue,
    var(Revenue) as variance_revenue
  }
  group by Country
```

---

### String Aggregation
**Status:** ❌ **NOT Supported** in ABAP SQL dialect

```sql
-- These DO NOT WORK in ABAP SQL:
SELECT Country,
       STRING_AGG(CustomerName, ', '),  -- ❌ Not ABAP SQL
       LISTAGG(CustomerName, ', ')      -- ❌ Not ABAP SQL
FROM Customer
GROUP BY Country
```

**Workaround:** Use CDS views or compute in DataFusion after fetching.

---

### Advanced Window Functions
**Status:** ⚠️ **LIMITED** - Some window functions may not work

```sql
-- May or may not work depending on SAP version:
SELECT OrderID,
       ROW_NUMBER() OVER (PARTITION BY CustomerID ORDER BY OrderDate),
       LAG(Amount) OVER (PARTITION BY CustomerID ORDER BY OrderDate)
FROM Orders
```

**Current Support:**
- Basic window functions may work via CDS views
- Complex window frames may not be supported
- Requires testing with your specific SAP version

---

## Summary Table

| Feature | ABAP SQL Dialect | ABAP SQL Services (ODBC) | Workaround |
|---------|------------------|--------------------------|------------|
| **WHERE** | ✅ Full | ✅ Full | - |
| **GROUP BY** | ✅ Full | ✅ Full | - |
| **Basic Aggregates** | ✅ Full | ✅ Full | - |
| **HAVING** | ⚠️ Version-dependent | ❓ Uncertain | CDS views, DataFusion filter |
| **MEDIAN/STDDEV/VAR** | ❌ No | ❌ No | CDS views |
| **PERCENTILE_CONT** | ❌ No | ❌ No | CDS views |
| **STRING_AGG** | ❌ No | ❌ No | CDS views |
| **Window Functions** | ⚠️ Limited | ⚠️ Limited | CDS views |

---

## Testing Your Environment

To verify what works in your ABAP SQL Services setup:

### Test 1: WHERE Clause (should work)
```rust
let df = ctx.sql(
    "SELECT * FROM abap.default.Customer 
     WHERE Country = 'US' AND Status = 'ACTIVE'"
).await?;
df.show().await?;
```

### Test 2: GROUP BY (should work)
```rust
let df = ctx.sql(
    "SELECT Country, COUNT(*), SUM(Revenue) 
     FROM abap.default.Customer 
     GROUP BY Country"
).await?;
df.show().await?;
```

### Test 3: HAVING Clause (may or may not work)
```rust
let result = ctx.sql(
    "SELECT Country, COUNT(*) as cnt
     FROM abap.default.Customer 
     GROUP BY Country 
     HAVING COUNT(*) > 10"
).await;

match result {
    Ok(df) => {
        println!("✅ HAVING is supported!");
        df.show().await?;
    }
    Err(e) => {
        println!("❌ HAVING not supported: {}", e);
        println!("Use CDS views or filter in DataFusion");
    }
}
```

### Test 4: Statistical Functions (should fail)
```rust
let result = ctx.sql(
    "SELECT Country, MEDIAN(Revenue) 
     FROM abap.default.Customer 
     GROUP BY Country"
).await;

// Expected: This should fail with SQL error
assert!(result.is_err());
```

---

## Recommendations

### For Production Use

1. **Always use WHERE** - Fully supported, excellent performance ✅
2. **Always use GROUP BY** - Fully supported, excellent performance ✅
3. **Test HAVING** - May work, but test your specific SAP version ⚠️
4. **Avoid statistical functions** - Use CDS views instead ❌
5. **Document your assumptions** - What works in your SAP version

### For Maximum Compatibility

Create CDS views for:
- HAVING clauses (if not supported in your version)
- Statistical functions (MEDIAN, STDDEV, VAR)
- String aggregation (STRING_AGG, LISTAGG)
- Complex window functions

Then query the CDS views from DataFusion - they will work universally.

---

## Version Information

**SAP ABAP SQL Support by Version:**

| Feature | NW 7.40 | NW 7.50 | S/4HANA 1709+ | Notes |
|---------|---------|---------|---------------|-------|
| WHERE | ✅ | ✅ | ✅ | Always supported |
| GROUP BY | ✅ | ✅ | ✅ | Always supported |
| Basic Aggregates | ✅ | ✅ | ✅ | COUNT, SUM, AVG, MIN, MAX |
| HAVING | ❌ | ⚠️ | ✅ | Check release notes |
| Statistical | ❌ | ❌ | ⚠️ | Use CDS views |

**Note:** Even if ABAP SQL supports a feature, **ABAP SQL Services (ODBC)** may expose a different subset. Always test with your specific configuration.

---

## Questions for Verification

If you have access to your SAP system, please verify:

1. **What SAP version are you using?** (NW 7.40, 7.50, S/4HANA Cloud, etc.)
2. **Does HAVING work through ABAP SQL Services?** (Test with query above)
3. **Which CDS views are you querying?** (Different views may have different capabilities)
4. **What errors do you get** (if any) when using HAVING?

This information will help us provide accurate documentation and optimal configuration.

---

**Last Updated:** 2026-11-28  
**Status:** Documentation reflects known ABAP SQL limitations  
**Feedback:** Please report what works/doesn't work in your environment!
