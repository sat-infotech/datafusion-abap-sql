//! Minimal ODBC connection test for ABAP SQL ODBC driver
//!
//! Based on SAP blog post:
//! https://community.sap.com/t5/technology-blog-posts-by-sap/rust-and-abap-odbc/ba-p/14118190
//!
//! This example tests the basic ODBC connection using ODBC 3.5 API
//! which is required for the ABAP SQL ODBC driver.

use odbc_api::{ConnectionOptions, Cursor, Environment};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Minimal ABAP SQL ODBC Test ===\n");

    // Get connection string from environment
    let conn_str = std::env::var("ABAP_ODBC_CONNECTION_STRING")
        .unwrap_or_else(|_| "DSN=S4_ABAP_SQL;UID=USERNAME;PWD=PASSWORD".to_string());

    println!("Creating ODBC environment (ODBC 3.5)...");
    let environment = Environment::new()?;
    println!("✅ Environment created\n");

    println!("Connecting to ABAP SQL...");
    let connection =
        environment.connect_with_connection_string(&conn_str, ConnectionOptions::default())?;
    println!("✅ Connected successfully!\n");

    // Test 1: Simple query on sys.dummy
    println!("=== Test 1: SELECT from SYS.DUMMY ===");
    let sql = "SELECT * FROM SYS.DUMMY";
    println!("SQL: {}", sql);

    match connection.execute(sql, (), None)? {
        Some(mut cursor) => {
            if let Some(mut row) = cursor.next_row()? {
                let mut buf = Vec::new();
                row.get_text(1, &mut buf)?;
                let result = String::from_utf8(buf)?;
                println!("Result: {:?}", result);
                println!("✅ Test 1 passed\n");
            }
        }
        None => {
            println!("❌ Empty result");
        }
    }

    // Test 2: Count from business partner table
    println!("=== Test 2: COUNT from I_BusinessPartner ===");
    let sql = "SELECT COUNT(*) FROM ZSQLSB.I_BusinessPartner";
    println!("SQL: {}", sql);

    match connection.execute(sql, (), None)? {
        Some(mut cursor) => {
            if let Some(mut row) = cursor.next_row()? {
                let mut count_buf = Vec::new();
                row.get_text(1, &mut count_buf)?;
                let count = String::from_utf8(count_buf)?.trim().to_string();
                println!("Count: {}", count);
                println!("✅ Test 2 passed\n");
            }
        }
        None => {
            println!("❌ Empty result");
        }
    }

    // Test 3: Simple query with filter
    println!("=== Test 3: SELECT with WHERE clause ===");
    let sql = "SELECT BusinessPartner, BusinessPartnerName FROM ZSQLSB.I_BusinessPartner WHERE BusinessPartner < '0000000005' LIMIT 3";
    println!("SQL: {}", sql);

    match connection.execute(sql, (), None)? {
        Some(mut cursor) => {
            println!("Results:");
            while let Some(mut row) = cursor.next_row()? {
                let mut bp_buf = Vec::new();
                let mut name_buf = Vec::new();

                row.get_text(1, &mut bp_buf)?;
                row.get_text(2, &mut name_buf)?;

                let bp = String::from_utf8_lossy(&bp_buf);
                let name = String::from_utf8_lossy(&name_buf);

                println!("  {} - {}", bp.trim(), name.trim());
            }
            println!("✅ Test 3 passed\n");
        }
        None => {
            println!("❌ Empty result");
        }
    }

    println!("=== All tests completed successfully! ===");

    Ok(())
}
