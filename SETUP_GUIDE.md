# Setup Guide - Running Examples

Complete guide to set up ODBC, configure connections, and run examples.

---

## Prerequisites

### 1. Install ODBC Driver Manager

#### Linux (Ubuntu/Debian)
```bash
sudo apt-get update
sudo apt-get install unixodbc unixodbc-dev
```

#### macOS
```bash
brew install unixodbc
```

#### Windows
Built-in - no installation needed.

### 2. Install SAP HANA Client with ODBC Driver

1. Download SAP HANA Client from [SAP Software Downloads](https://support.sap.com/swdc)
2. Install with ODBC components:
   ```bash
   # Linux/Mac
   sudo ./hdbinst --batch
   
   # Verify installation
   ls /usr/sap/hdbclient/libodbcHDB.so  # Linux
   ls /Applications/sap/hdbclient/libodbcHDB.dylib  # macOS
   ```

---

## ODBC Configuration

### Option 1: Connection String Only (Recommended)

**No `odbcinst.ini` needed** if you use full connection string with driver path.

Set environment variable:
```bash
export ABAP_ODBC_CONNECTION_STRING="Driver=/usr/sap/hdbclient/libodbcHDB.so;ServerNode=your-host.com:443;UID=YOUR_USER;PWD=YOUR_PASSWORD"
```

### Option 2: Use System ODBC Configuration

If you want to use `Driver={HDBODBC}` syntax, configure ODBC properly.

#### Step 1: Create/Edit `odbcinst.ini`

**Location:**
- Linux: `/etc/odbcinst.ini` (system) or `~/.odbcinst.ini` (user)
- macOS: `/usr/local/etc/odbcinst.ini` or `~/.odbcinst.ini`
- Windows: Use ODBC Data Source Administrator (odbcad32.exe)

**Content (Linux):**
```ini
[HDBODBC]
Description = SAP HANA ODBC Driver
Driver = /usr/sap/hdbclient/libodbcHDB.so
```

**Content (macOS):**
```ini
[HDBODBC]
Description = SAP HANA ODBC Driver
Driver = /Applications/sap/hdbclient/libodbcHDB.dylib
```

#### Step 2: Verify ODBC Configuration

```bash
# List configured drivers
odbcinst -q -d

# Should show:
[HDBODBC]

# Test driver (check for errors)
odbcinst -q -d -n HDBODBC
```

#### Step 3: (Optional) Create `odbc.ini` for DSN

**Location:** Same as `odbcinst.ini`

**Content:**
```ini
[SAP_HANA]
Driver = HDBODBC
ServerNode = your-host.com:443
UID = YOUR_USER
PWD = YOUR_PASSWORD
```

Then use DSN in connection string:
```bash
export ABAP_ODBC_CONNECTION_STRING="DSN=SAP_HANA"
```

---

## Connection String Format

### Full Format (ABAP SQL Services)

```
Driver={HDBODBC};
ServerNode=<host>:<port>;
UID=<username>;
PWD=<password>;
TypeMap=semantic;
Client=<sap_client>;
ServicePath=/sap/bc/sql/sql1/sap/<CDS_VIEW>
```

### Real Example

```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};ServerNode=api.s4hana.cloud.sap:443;UID=MYUSER;PWD=MyP@ssw0rd;TypeMap=semantic;Client=100;ServicePath=/sap/bc/sql/sql1/sap/I_CUSTOMER"
```

### Connection String Parameters

| Parameter | Required | Description | Example |
|-----------|----------|-------------|---------|
| `Driver` | Yes | ODBC driver name or path | `{HDBODBC}` or `/usr/sap/hdbclient/libodbcHDB.so` |
| `ServerNode` | Yes | Host and port | `api.example.com:443` |
| `UID` | Yes | Username | `MYUSER` |
| `PWD` | Yes | Password | `MyP@ssw0rd` |
| `Client` | No | SAP client number | `100` |
| `TypeMap` | No | Type mapping (use `semantic`) | `semantic` |
| `ServicePath` | No | ABAP SQL service path | `/sap/bc/sql/sql1/sap/I_CUSTOMER` |
| `encrypt` | No | Enable TLS/SSL | `true` |
| `sslValidateCertificate` | No | Validate SSL cert | `true` |

---

## Setup for Examples

### Step 1: Set Environment Variable

```bash
# Linux/macOS
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};ServerNode=your-host:443;UID=USER;PWD=PASS;ServicePath=/sap/bc/sql/sql1/sap/YOUR_CDS_VIEW"

# Windows (PowerShell)
$env:ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};ServerNode=your-host:443;UID=USER;PWD=PASS;ServicePath=/sap/bc/sql/sql1/sap/YOUR_CDS_VIEW"
```

**Security Note:** Never commit credentials to git. Use environment variables or secret management.

### Step 2: Identify Your CDS View

You need to know which CDS view to query. Common examples:
- `I_CUSTOMER` - Customer master data
- `I_SALESORDER` - Sales orders
- `I_PRODUCT` - Product data
- `ZI_*` - Custom CDS views (Z prefix)

Ask your SAP admin or check in SAP GUI:
- Transaction: `SE11` or `SE16`
- Look for CDS views starting with `I_` or `ZI_`

### Step 3: Build the Project

```bash
cd /path/to/datafusion-abap-sql
cargo build --release
```

---

## Running Examples

### Example 1: Basic Query

```bash
cargo run --example abap_only_query
```

**What it does:**
- Connects to ABAP SQL Service
- Runs simple SELECT with WHERE clause
- Demonstrates filter pushdown

**Expected output:**
```
Creating ABAP catalog...
=== Example 1: Simple query with projection and filter pushdown ===
+------------+---------------+---------+
| CustomerID | CustomerName  | Country |
+------------+---------------+---------+
| 100001     | Acme Corp     | US      |
| 100002     | XYZ Ltd       | US      |
+------------+---------------+---------+
```

### Example 2: Aggregate Pushdown

```bash
cargo run --example aggregate_pushdown_demo
```

**What it does:**
- GROUP BY with COUNT, SUM, AVG
- Tests HAVING clause (may fail if not supported)
- Shows execution plan

**If HAVING fails:**
```
Error: SQL error: HAVING clause not supported
```
Expected - see ABAP_SQL_LIMITATIONS.md

### Example 3: Scalar Functions

```bash
cargo run --example scalar_functions_demo
```

**What it does:**
- Tests UPPER, LOWER, SUBSTRING
- Tests numeric functions
- Tests date functions

**If functions fail:**
```
Error: SQL error: Function TRIM not supported
```
Expected - most functions may not work in ABAP SQL dialect

### Example 4: Federated Query

```bash
cargo run --example federated_query
```

**What it does:**
- Joins ABAP table with local Parquet file
- Demonstrates federation capabilities

**Requires:** Sample Parquet file (creates automatically)

---

## Troubleshooting

### Error: "Driver not found"

**Symptom:**
```
Error: [unixODBC][Driver Manager]Can't open lib 'HDBODBC'
```

**Solution:**
1. Check if ODBC driver is installed:
   ```bash
   ls /usr/sap/hdbclient/libodbcHDB.so
   ```

2. Update `odbcinst.ini` with correct path

3. Or use full driver path in connection string:
   ```bash
   Driver=/usr/sap/hdbclient/libodbcHDB.so
   ```

### Error: "Cannot connect to server"

**Symptom:**
```
Error: Connection failed: Cannot establish connection
```

**Solution:**
1. Verify host and port are correct
2. Check if firewall allows connection
3. Test with SAP HANA Studio or hdbsql:
   ```bash
   /usr/sap/hdbclient/hdbsql -n your-host:443 -u USER -p PASS
   ```

### Error: "Authentication failed"

**Symptom:**
```
Error: Authentication failed: invalid credentials
```

**Solution:**
1. Verify username and password
2. Check if user has access to ABAP SQL Services
3. Verify SAP client number is correct

### Error: "Service path not found"

**Symptom:**
```
Error: Service /sap/bc/sql/sql1/sap/ZI_VIEW not found
```

**Solution:**
1. Verify CDS view name (case-sensitive!)
2. Check if view exists: SAP GUI → SE11 → CDS View
3. Verify ABAP SQL Services is enabled
4. Try with standard view: `I_CUSTOMER`

### Error: "HAVING clause not supported"

**Symptom:**
```
Error: SQL error near HAVING
```

**Solution:**
This is expected! ABAP SQL Services may not support HAVING.
See `ABAP_SQL_LIMITATIONS.md` for workarounds:
1. Use CDS view with HAVING pre-defined
2. Filter in DataFusion after aggregation

### Error: "Function TRIM not supported"

**Symptom:**
```
Error: SQL error: Unknown function TRIM
```

**Solution:**
This is expected! ABAP SQL only supports basic functions.
See `ABAP_SQL_LIMITATIONS.md` for supported functions.

---

## Testing Your Environment

Create a test script to verify what works:

```rust
// test_connection.rs
use datafusion::prelude::*;
use datafusion_abap_sql::prelude::*;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let conn_str = std::env::var("ABAP_ODBC_CONNECTION_STRING")
        .expect("Set ABAP_ODBC_CONNECTION_STRING");
    
    let config = AbapConnectionConfig::new(conn_str);
    let catalog = AbapCatalogProvider::try_new(config).await?;
    
    let ctx = SessionContext::new();
    ctx.register_catalog("abap", Arc::new(catalog));
    
    // Test 1: Basic SELECT
    println!("Test 1: Basic SELECT");
    let result = ctx.sql("SELECT * FROM abap.default.YOUR_VIEW LIMIT 5").await;
    match result {
        Ok(df) => {
            println!("✅ Basic SELECT works");
            df.show().await?;
        }
        Err(e) => println!("❌ Basic SELECT failed: {}", e),
    }
    
    // Test 2: WHERE clause
    println!("\nTest 2: WHERE clause");
    let result = ctx.sql("SELECT * FROM abap.default.YOUR_VIEW WHERE 1=1 LIMIT 5").await;
    match result {
        Ok(_) => println!("✅ WHERE works"),
        Err(e) => println!("❌ WHERE failed: {}", e),
    }
    
    // Test 3: HAVING clause
    println!("\nTest 3: HAVING clause");
    let result = ctx.sql(
        "SELECT Country, COUNT(*) as cnt 
         FROM abap.default.YOUR_VIEW 
         GROUP BY Country 
         HAVING COUNT(*) > 1"
    ).await;
    match result {
        Ok(_) => println!("✅ HAVING works in your environment!"),
        Err(e) => println!("❌ HAVING not supported: {}", e),
    }
    
    Ok(())
}
```

Run:
```bash
cargo run --bin test_connection
```

---

## Security Best Practices

### 1. Never Hardcode Credentials

❌ **Bad:**
```rust
let conn_str = "Driver={HDBODBC};UID=admin;PWD=password123;...";
```

✅ **Good:**
```rust
let conn_str = std::env::var("ABAP_ODBC_CONNECTION_STRING")
    .expect("Set ABAP_ODBC_CONNECTION_STRING environment variable");
```

### 2. Use Secret Management

For production:
```bash
# AWS Secrets Manager
aws secretsmanager get-secret-value --secret-id abap-connection \
  --query SecretString --output text | \
  jq -r .connection_string | \
  export ABAP_ODBC_CONNECTION_STRING

# HashiCorp Vault
export ABAP_ODBC_CONNECTION_STRING=$(vault kv get -field=connection_string secret/abap)
```

### 3. Enable TLS/SSL

```bash
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};ServerNode=host:443;UID=USER;PWD=PASS;encrypt=true;sslValidateCertificate=true"
```

### 4. Use Read-Only User

Create SAP user with read-only permissions for ABAP SQL Services.

---

## Quick Start Checklist

- [ ] Install ODBC driver manager
- [ ] Install SAP HANA Client
- [ ] Configure `odbcinst.ini` (or use full driver path)
- [ ] Get CDS view name from SAP admin
- [ ] Get connection details (host, port, user, password)
- [ ] Set `ABAP_ODBC_CONNECTION_STRING` environment variable
- [ ] Run `cargo build --release`
- [ ] Run `cargo run --example abap_only_query`
- [ ] Test what works in your environment
- [ ] Read `ABAP_SQL_LIMITATIONS.md` for limitations

---

## Next Steps

1. **Start simple:** Test basic SELECT first
2. **Verify functions:** Test what works in your ABAP SQL Services version
3. **Document findings:** Note your SAP version and what works
4. **Use CDS views:** For unsupported features
5. **Report back:** Help improve documentation!

---

## Getting Help

**Connection Issues:**
- Check SAP HANA Client installation
- Verify ODBC configuration with `odbcinst -q -d`
- Test connection with `hdbsql` command

**SQL Errors:**
- See `ABAP_SQL_LIMITATIONS.md` for supported features
- Try with standard CDS view (e.g., `I_CUSTOMER`)
- Verify CDS view exists in SE11

**Feature Support:**
- Test your environment with examples
- Report what works/doesn't work
- Use CDS views for unsupported features

---

**Ready to test!** Set your connection string and run the examples to see what works in your SAP environment.
