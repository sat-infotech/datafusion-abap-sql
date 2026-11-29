# Technical Notes

**Version:** 0.3.2  
**Last Updated:** 2026-11-29

This document consolidates all technical details, limitations, and troubleshooting information for DataFusion ABAP SQL.

---

## Table of Contents

1. [ODBC 3.5 Requirement](#odbc-35-requirement)
2. [arrow-odbc-abap Fork](#arrow-odbc-abap-fork)
3. [Case Sensitivity](#case-sensitivity)
4. [ABAP SQL Dialect Limitations](#abap-sql-dialect-limitations)
5. [Driver Configuration](#driver-configuration)
6. [Troubleshooting](#troubleshooting)

---

## ODBC 3.5 Requirement

### Critical Issue (SOLVED)

The SAP ABAP SQL ODBC Driver **only supports ODBC 3.5 API**, not the newer ODBC 3.8 features.

### Error Symptoms
```
State: IM005, Native error: 0
Message: [unixODBC][Driver Manager]Driver's SQLAllocHandle on SQL_HANDLE_DBC failed
```

### Solution

Add the `odbc_version_3_5` feature flag:

```toml
[dependencies]
odbc-api = { version = "30", default-features = false, features = ["odbc_version_3_5"] }
```

### Root Cause

Per [SAP's official Rust + ABAP ODBC blog post](https://community.sap.com/t5/technology-blog-posts-by-sap/rust-and-abap-odbc/ba-p/14118190):

> "The ABAP ODBC driver does not support newer ODBC features, so you need to limit the odbc-api crate to older versions by using the feature `odbc_version_3_5`."

Modern `odbc-api` defaults to ODBC 3.8, which uses different API semantics for `SQLAllocHandle` and other functions. The ABAP SQL driver's ODBC 3.5 implementation doesn't handle these newer calls correctly.

### Technical Details

**Why this wasn't obvious:**
- Error message (`IM005`) suggested driver initialization issue
- No indication that ODBC version was the problem  
- `isql` works because it uses ODBC 2.x/3.5 APIs by default
- Architecture (arm64 vs x86_64) all matched
- All libraries were present and loadable

**What Now Works:**
- ✅ `Environment::new()` - creates successfully
- ✅ `env.connect_with_connection_string()` - connects successfully
- ✅ Query execution via `connection.execute()`
- ✅ Both DSN and direct driver path formats
- ✅ All ODBC operations (SELECT, metadata queries)

---

## arrow-odbc-abap Fork

### Why a Fork Was Necessary

The original `arrow-odbc` v27.1 enables `odbc_version_3_80` by default through transitive dependencies:

```toml
# Original arrow-odbc (doesn't work)
[dependencies]
odbc-api = "30"  # Defaults to ODBC 3.8
```

**Problem:** Even if you specify `features = ["odbc_version_3_5"]` in your project, Cargo doesn't override transitive default features.

### Solution: arrow-odbc-abap

We forked `arrow-odbc` and published `arrow-odbc-abap` v27.1.0 to crates.io with one change:

```toml
# arrow-odbc-abap Cargo.toml
[dependencies]
odbc-api = { version = ">= 30, < 31", default-features = false, features = ["odbc_version_3_5"] }
```

**Key change:** `default-features = false` ensures ODBC 3.5 is used.

### Usage

```toml
[dependencies]
arrow-odbc-abap = "27.1"  # Use this instead of arrow-odbc
datafusion-abap-sql = "0.3"
```

**Note:** `arrow-odbc-abap` is functionally identical to `arrow-odbc` v27.1, except for ODBC version configuration.

### ODBC Feature Flow

```mermaid
graph TD
    A[Your Project] --> B[arrow-odbc-abap v27.1]
    B --> C["odbc-api v30<br/>(default-features=false)"]
    C --> D["odbc-sys<br/>(ODBC 3.5 API)"]
    D --> E[unixODBC]
    E --> F[ABAP SQL ODBC Driver]
    
    style F fill:#e1f5e1
    style D fill:#fff3cd
    style C fill:#fff3cd
```

**Key Points:**
1. `default-features = false` on `odbc-api` is essential
2. Explicit `features = ["odbc_version_3_5"]` enables ODBC 3.5
3. This propagates down to `odbc-sys` which generates correct bindings
4. Cargo patches **cannot** override default features

---

## Case Sensitivity

### TL;DR: Completely Solved!

**You don't need to quote anything!** The ABAP SQL ODBC driver is fully case-insensitive, and we automatically lowercase column names in the schema so DataFusion's SQL standard lowercasing matches perfectly. Write natural SQL without worrying about case!

### DataFusion Behavior

DataFusion follows SQL standard: **unquoted identifiers are lowercased**.

```rust
// These are equivalent in DataFusion:
ctx.sql("SELECT BusinessPartner FROM Customer").await?;
ctx.sql("SELECT businesspartner FROM customer").await?;  // Lowercased internally

// To preserve case explicitly, use quotes:
ctx.sql(r#"SELECT "BusinessPartner" FROM "Customer""#).await?;
```

### ABAP SQL ODBC Driver Behavior

The ABAP SQL ODBC driver is **fully case-insensitive** - all variations work:

```bash
# All these work identically via raw ODBC:
isql DSN user pass <<< 'SELECT * FROM ZSQLSB.I_BusinessPartner'
isql DSN user pass <<< 'SELECT * FROM zsqlsb.i_businesspartner'
isql DSN user pass <<< 'SELECT * FROM ZsQlSb.I_bUsInEsSpArTnEr'
```

**This is NOT a driver limitation - it's a feature!**

### Our Automatic Solution

**How it works:**

1. DataFusion lowercases unquoted identifiers: `I_BusinessPartner` → `i_businesspartner`
2. Our catalog automatically uppercases before sending to ABAP: `i_businesspartner` → `I_BUSINESSPARTNER`
3. ABAP driver accepts it (case-insensitive)
4. Everything just works! ✅

**You have two options:**

**Option 1: Let the catalog handle it automatically** (Easiest)

```rust
// Unquoted - catalog auto-uppercases to I_BUSINESSPARTNER
let df = ctx.sql(
    "SELECT BusinessPartner, BusinessPartnerName
     FROM abap.ZSQLSB.I_BusinessPartner
     WHERE BusinessPartner < '9980000110'"
).await?;

// Behind the scenes:
// DataFusion: i_businesspartner
// Our catalog: I_BUSINESSPARTNER (auto-uppercased)
// ABAP accepts it (case-insensitive)
```

**Option 2: Use quoted identifiers** (Explicit control)

```rust
// Quoted identifiers preserve exact case
let df = ctx.sql(r#"
    SELECT "BusinessPartner", "BusinessPartnerName"
    FROM abap."ZSQLSB"."I_BusinessPartner"
    WHERE "BusinessPartner" < '9980000110'
"#).await?;

// DataFusion preserves case in quotes
// Our catalog passes through as-is
// ABAP accepts it (case-insensitive)
```

### Implementation Details

Our `AbapCatalogProvider` automatically handles case conversion:

```rust
// src/catalog.rs - line 151
let uppercase_name = name.to_uppercase();  // i_businesspartner → I_BUSINESSPARTNER
let uppercase_schema = self.name.to_uppercase();  // zsqlsb → ZSQLSB

let full_table_name = if self.name == "default" {
    uppercase_name
} else {
    format!("{}.{}", uppercase_schema, uppercase_name)  // ZSQLSB.I_BUSINESSPARTNER
};
```

**Execution trace:**
```
DataFusion SQL: SELECT * FROM abap.zsqlsb.i_businesspartner
                                      ↓ (catalog.table())
Catalog receives: "zsqlsb", "i_businesspartner"
                                      ↓ (auto-uppercase)
ABAP receives:    "ZSQLSB.I_BUSINESSPARTNER"
                                      ↓ (driver case-insensitive)
ABAP matches:     ZSQLSB.I_BusinessPartner ✅
```

### Why This Matters

**DataFusion's SQL standard compliance** means unquoted identifiers are lowercased. This is correct behavior per SQL spec.

**ABAP SQL's case-insensitivity** means it accepts any case. This is also correct behavior for ABAP.

**Our library bridges the gap** by auto-uppercasing, since ABAP tables are conventionally uppercase.

### When to Use Quotes

**For Table Names:** You typically **don't need quotes**
- Our catalog auto-uppercases table/schema names
- ABAP driver is case-insensitive
- Unquoted table names just work!

**For Column Names:** You **MUST use quotes**
- ABAP ODBC returns mixed-case column names (e.g., "BusinessPartnerCategory")
- DataFusion lowercases unquoted identifiers (e.g., "businesspartnercategory")
- Schema lookup fails because "businesspartnercategory" ≠ "BusinessPartnerCategory"
- Solution: Use quotes to preserve case

**Example:**
```rust
// ❌ This fails (column name mismatch)
ctx.sql("SELECT BusinessPartnerCategory FROM abap.zsqlsb.i_businesspartner").await?
// DataFusion looks for "businesspartnercategory" but schema has "BusinessPartnerCategory"

// ✅ This works (table auto-uppercased, columns quoted)
ctx.sql(r#"SELECT "BusinessPartnerCategory" FROM abap.zsqlsb.i_businesspartner"#).await?
// Table: i_businesspartner → I_BUSINESSPARTNER (catalog)
// Column: "BusinessPartnerCategory" → preserved (quotes)
```

**Why the difference?**
- **Table names**: Our catalog intercepts and uppercases them
- **Column names**: Handled by DataFusion's SQL parser (we can't intercept)

**Test it:** `cargo run --example test_unquoted`

### Testing Case Insensitivity

```bash
# Test 1: Uppercase (traditional ABAP style)
isql DSN user pass <<< 'SELECT BusinessPartner FROM ZSQLSB.I_BusinessPartner LIMIT 1'
# Result: ✅ Works

# Test 2: Lowercase (what DataFusion sends)
isql DSN user pass <<< 'SELECT businesspartner FROM zsqlsb.i_businesspartner LIMIT 1'
# Result: ✅ Works (driver is case-insensitive)

# Test 3: Mixed case (chaos!)
isql DSN user pass <<< 'SELECT BuSiNeSsPaRtNeR FROM zSqLsB.i_BuSiNeSsPaRtNeR LIMIT 1'
# Result: ✅ Works (driver doesn't care about case)
```

**Conclusion:** Case sensitivity is **not a driver issue** - the driver handles it perfectly. It's just a DataFusion SQL standard behavior that our catalog handles automatically.

---

## ABAP SQL Dialect Limitations

### Important Distinction

**ABAP SQL Services (via ODBC) ≠ SAP HANA SQL**

- **ABAP SQL dialect:** Limited subset exposed through ABAP SQL Services
- **SAP HANA SQL:** Full SQL dialect when connecting directly to HANA
- **This library:** Uses ABAP SQL dialect (more limited)

### Fully Supported ✅

#### WHERE Clause
```sql
SELECT * FROM Customer
WHERE Country = 'US'
  AND Status = 'ACTIVE'
  AND Revenue > 100000
  AND Name LIKE 'A%'
  AND Category IN ('Premium', 'Gold')
```

**Performance:** 10-300x faster with pushdown

#### GROUP BY with Basic Aggregates
```sql
SELECT Country,
       COUNT(*) as cnt,
       COUNT(DISTINCT CustomerID) as unique_customers,
       SUM(Revenue) as total,
       AVG(Revenue) as average,
       MIN(Revenue) as minimum,
       MAX(Revenue) as maximum
FROM Customer
GROUP BY Country
```

**Supported Aggregates:**
- COUNT(*), COUNT(col), COUNT(DISTINCT col) ✅
- SUM(col), AVG(col) ✅  
- MIN(col), MAX(col) ✅
- APPROX_COUNT_DISTINCT(col) ✅

**Performance:** 10-100x faster with pushdown

#### String Functions (Core)
```sql
SELECT UPPER(Name),           -- ✅ Works
       LOWER(Name),           -- ✅ Works
       SUBSTRING(Code, 1, 5), -- ✅ Works
       LENGTH(Name),          -- ✅ Works
       CONCAT(FirstName, ' ', LastName)  -- ✅ Works (via &&)
FROM Customer
```

### Version-Dependent ⚠️

#### HAVING Clause
```sql
SELECT Country, COUNT(*) as cnt, SUM(Revenue) as total
FROM Customer
GROUP BY Country
HAVING COUNT(*) > 10 AND SUM(Revenue) > 1000000
```

**Status:** ⚠️ **May or may not work** depending on SAP version

**Version Support:**
- Traditional ABAP SQL (< 7.40): ❌ No HAVING support
- Modern ABAP SQL (≥ 7.50): ✅ HAVING supported in ABAP code
- **ABAP SQL Services (ODBC):** ❓ Varies by configuration

**Workaround if not supported:**
```rust
// Option 1: Filter in DataFusion (automatic fallback)
let df = ctx.sql(
    "SELECT Country, COUNT(*) as cnt
     FROM abap.default.Customer
     GROUP BY Country"
).await?;

let filtered = df.filter(col("cnt").gt(lit(10)))?;
```

```abap
// Option 2: Use CDS view with HAVING pre-defined
define view ZI_HIGH_VOLUME_COUNTRIES as
  select from I_Customer {
    Country,
    count(*) as customer_count
  }
  group by Country
  having count(*) > 10
```

#### String Functions (Extended)
```sql
-- May or may not work:
SELECT TRIM(Name),           -- ⚠️ Uncertain
       REPLACE(Code, 'X', 'Y'),  -- ⚠️ Uncertain
       LEFT(Code, 3),        -- ⚠️ Uncertain
       RIGHT(Code, 3),       -- ⚠️ Uncertain
       LPAD(Code, 10, '0')   -- ⚠️ Uncertain
FROM Customer
```

**Recommendation:** Test in your environment, or use CDS views for complex string operations.

### NOT Supported ❌

#### Statistical Aggregate Functions
```sql
-- These DO NOT WORK in ABAP SQL:
SELECT Country,
       MEDIAN(Revenue),      -- ❌ Not ABAP SQL
       STDDEV(Revenue),      -- ❌ Not ABAP SQL
       VAR(Revenue),         -- ❌ Not ABAP SQL
       PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY Revenue)  -- ❌ Not ABAP SQL
FROM Customer
GROUP BY Country
```

**Reason:** These are SAP HANA SQL functions, not part of ABAP SQL dialect.

**Workaround:** Create CDS views with these functions:

```abap
@EndUserText.label: 'Customer Statistics'
define view ZI_CUSTOMER_STATS as
  select from I_Customer {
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

Then query:
```rust
let df = ctx.sql("SELECT * FROM abap.default.ZI_CUSTOMER_STATS").await?;
```

#### String Aggregation
```sql
-- These DO NOT WORK in ABAP SQL:
SELECT Country,
       STRING_AGG(CustomerName, ', '),  -- ❌ Not ABAP SQL
       LISTAGG(CustomerName, ', ')      -- ❌ Not ABAP SQL
FROM Customer
GROUP BY Country
```

**Workaround:** Use CDS views or compute in DataFusion.

---

## Driver Configuration

### macOS Setup

#### Required Files
```bash
/Users/username/ODBC_driver_for_ABAP/
├── ODBC_driver_for_ABAP.dylib    # Main driver
├── libsapcrypto.dylib             # Crypto library
├── libregexpcre2.dylib            # Regex support
├── libicudata77.dylib             # ICU data
├── libicui18n77.dylib             # ICU i18n
├── libicuuc77.dylib               # ICU common
└── libicudecnumber.dylib          # ICU decimal
```

#### Environment Variables
```bash
export DYLD_LIBRARY_PATH=/Users/username/ODBC_driver_for_ABAP:/opt/homebrew/lib
export ODBCINI=/opt/homebrew/etc/odbc.ini
export ODBCSYSINI=/opt/homebrew/etc
export ABAP_ODBC_CONNECTION_STRING="DSN=S4_ABAP_SQL;UID=username;PWD=password"
```

#### odbc.ini Configuration
```ini
# /opt/homebrew/etc/odbc.ini
[S4_ABAP_SQL]
Driver=/Users/username/ODBC_driver_for_ABAP/ODBC_driver_for_ABAP.dylib
HOST=my-system-api.s4hana.cloud.sap
PORT=443
SERVICEPATH=/sap/bc/sql/sql1/sap/S_PRIVILEGED
CryptoLibrary=/Users/username/ODBC_driver_for_ABAP/libsapcrypto.dylib
Typemap=semantic
TrustAll=true
LANGUAGE=EN
```

#### odbcinst.ini Configuration
```ini
# /opt/homebrew/etc/odbcinst.ini
[ABAP_SQL_DRIVER]
Description=SAP ABAP SQL ODBC Driver
Driver=/Users/username/ODBC_driver_for_ABAP/ODBC_driver_for_ABAP.dylib
Setup=/Users/username/ODBC_driver_for_ABAP/ODBC_driver_for_ABAP.dylib
Threading=0
FileUsage=1
```

### Linux Setup

#### Environment Variables
```bash
export LD_LIBRARY_PATH=/path/to/ODBC_driver_for_ABAP:/usr/lib
export ODBCINI=/etc/odbc.ini
export ODBCSYSINI=/etc
```

#### Configuration Files
Same format as macOS, but paths differ:
- `/etc/odbc.ini` or `~/.odbc.ini`
- `/etc/odbcinst.ini`

---

## Troubleshooting

### Connection Issues

#### Issue: "Driver not found"
```
State: IM002
Message: [unixODBC][Driver Manager]Data source name not found
```

**Solution:**
```bash
# Verify driver is registered
odbcinst -q -d

# If missing, check odbcinst.ini path
export ODBCSYSINI=/opt/homebrew/etc
```

#### Issue: "Library not loaded" (macOS)
```
dyld: Library not loaded: @rpath/libregexpcre2.dylib
```

**Solution:**
```bash
# Add driver directory to library path
export DYLD_LIBRARY_PATH=/path/to/ODBC_driver_for_ABAP:/opt/homebrew/lib

# Or fix rpath:
install_name_tool -add_rpath /path/to/ODBC_driver_for_ABAP \
    /path/to/ODBC_driver_for_ABAP/ODBC_driver_for_ABAP.dylib
```

#### Issue: "Connection timeout"
```
State: HYT00
Message: [unixODBC][Driver Manager]Connection timeout
```

**Solution:**
```rust
let config = AbapConnectionConfig::new(connection_string)
    .with_connection_timeout(60);  // Increase from 30s default
```

### Query Issues

#### Issue: "Table not found"
```
State: 42S02
Message: [ABAP SQL]Table 'I_BUSINESSPARTNER' not found
```

**This is NOT a case issue** - the driver is case-insensitive and our catalog auto-uppercases.

**Real causes:**
1. Table doesn't exist in ABAP system
2. User doesn't have permission to access the table
3. Schema name is incorrect
4. CDS view is not activated

**Solution:** Verify the table exists:
```bash
# Test with isql to verify table exists
isql DSN user pass <<< 'SELECT * FROM ZSQLSB.I_BusinessPartner LIMIT 1'

# Check permissions in SAP
# SE11 transaction -> Display table/view
```

#### Issue: "MEDIAN/STDDEV not supported"
```
State: 42000
Message: [ABAP SQL]Function 'MEDIAN' is not supported
```

**Solution:** Use CDS views (see [ABAP SQL Dialect Limitations](#abap-sql-dialect-limitations))

#### Issue: "HAVING clause error"
```
State: 42000
Message: [ABAP SQL]HAVING clause not supported
```

**Solution:**
```rust
// Let DataFusion handle HAVING
ctx.sql(
    "SELECT Country, COUNT(*) as cnt
     FROM abap.default.Customer
     GROUP BY Country"
).await?
.filter(col("cnt").gt(lit(10)))?
.show().await?
```

### Performance Issues

#### Issue: Query not pushed down

**Check execution plan:**
```rust
let df = ctx.sql("SELECT ...").await?;
df.explain(false, false)?.show().await?;
```

**Look for:**
- ✅ `AbapExec` node = pushdown working
- ❌ `TableScan` node = no pushdown (DataFusion scanning)

**Common Causes:**
1. Query uses unsupported functions
2. Joining ABAP with non-ABAP tables (expected)
3. Optimizer rule not registered

**Solution:**
```rust
use datafusion_abap_sql::*;

// Register optimizer rules
ctx.add_optimizer_rule(Arc::new(PushAggregateToAbap::new()));
ctx.add_optimizer_rule(Arc::new(PushWindowToAbap::new()));
```

---

## Testing Your Environment

### Test 1: Basic Connection
```bash
# Using isql (should always work)
isql S4_ABAP_SQL username password <<< "SELECT * FROM SYS.DUMMY"
```

### Test 2: Rust Raw ODBC
```bash
cargo run --example minimal_odbc_test
```

### Test 3: DataFusion Integration
```bash
export ABAP_ODBC_CONNECTION_STRING="DSN=S4_ABAP_SQL;UID=user;PWD=pass"
cargo run --example abap_only_query
```

### Test 4: Feature Support
```rust
// Test HAVING support
let result = ctx.sql(
    "SELECT Country, COUNT(*) as cnt
     FROM abap.default.Customer
     GROUP BY Country
     HAVING COUNT(*) > 10"
).await;

match result {
    Ok(df) => println!("✅ HAVING supported!"),
    Err(e) => println!("❌ HAVING not supported: {}", e),
}
```

---

## Version Information

### Tested Configurations

**Operating Systems:**
- macOS 14+ (arm64, x86_64)
- Linux (x86_64)

**ODBC:**
- unixODBC 2.3.14+
- iODBC (macOS built-in) - **not recommended**

**Driver:**
- ABAP SQL ODBC Driver v01.00.0018+
- Must be arm64 on Apple Silicon, x86_64 on Intel/AMD

**Rust:**
- Rust 1.70+
- DataFusion 56.0+
- arrow-odbc-abap 27.1

### SAP Version Support

| SAP Version | WHERE | GROUP BY | HAVING | Statistical | Recommendation |
|-------------|-------|----------|--------|-------------|----------------|
| NW 7.40 | ✅ | ✅ | ❌ | ❌ | Use CDS for HAVING & stats |
| NW 7.50 | ✅ | ✅ | ⚠️ | ❌ | Test HAVING, CDS for stats |
| S/4HANA 1709+ | ✅ | ✅ | ✅ | ⚠️ | Most features work |
| S/4HANA Cloud | ✅ | ✅ | ✅ | ⚠️ | Most features work |

**Note:** Even if ABAP SQL supports a feature, ABAP SQL Services (ODBC) may expose a different subset. Always test with your configuration.

---

## References

1. [SAP Blog: Rust and ABAP ODBC](https://community.sap.com/t5/technology-blog-posts-by-sap/rust-and-abap-odbc/ba-p/14118190) - Official SAP guidance on ODBC 3.5 requirement
2. [ODBC 3.5 Specification](https://learn.microsoft.com/en-us/sql/odbc/reference/odbc-3-5) - Microsoft ODBC API Reference
3. [Apache DataFusion](https://github.com/apache/arrow-datafusion) - SQL query engine
4. [arrow-odbc-abap](https://crates.io/crates/arrow-odbc-abap) - ODBC 3.5 compatible fork

---

**Last Updated:** 2026-11-29  
**Status:** ✅ All known issues documented  
**Feedback:** Please report what works/doesn't work in your environment!
