//! Schema discovery and SAP type mapping

use crate::connection::AbapConnectionPool;
use crate::error::{AbapError, Result};
use arrow::array::RecordBatchReader;
use arrow_odbc_abap::OdbcReaderBuilder;
use arrow_schema::{DataType, Field, Schema};

/// Infer the Arrow schema for an ABAP SQL table/view
///
/// This executes a metadata-only query (`SELECT * FROM <table> WHERE 1 = 0`)
/// and inspects the result set metadata via arrow-odbc-abap.
pub async fn infer_schema(pool: &AbapConnectionPool, table_name: &str) -> Result<Schema> {
    let table_name = table_name.to_string();
    let pool = pool.clone();

    tokio::task::spawn_blocking(move || {
        pool.config(); // Get config for batch size
        let environment = pool.environment().clone();
        let config = pool.config();

        let env = environment.lock();
        let connection = env
            .connect_with_connection_string(
                &config.connection_string,
                odbc_api::ConnectionOptions::default(),
            )
            .map_err(|e| {
                AbapError::schema_inference(format!(
                    "Failed to connect for schema inference: {}",
                    e
                ))
            })?;

        // Execute metadata-only query
        // Handle schema.table format by quoting each part separately
        let quoted_table = if table_name.contains('.') {
            // Split schema.table and quote each part
            let parts: Vec<&str> = table_name.split('.').collect();
            parts
                .iter()
                .map(|part| quote_identifier(part))
                .collect::<Vec<_>>()
                .join(".")
        } else {
            quote_identifier(&table_name)
        };

        let query = format!("SELECT * FROM {} WHERE 1 = 0", quoted_table);
        tracing::debug!("Schema inference query: {}", query);

        let mut stmt = connection
            .prepare(&query)
            .map_err(|e| AbapError::schema_inference(format!("Failed to prepare query: {}", e)))?;

        let cursor = stmt
            .execute(())
            .map_err(|e| {
                AbapError::schema_inference(format!("Failed to execute schema query: {}", e))
            })?
            .ok_or_else(|| AbapError::schema_inference("No result set for schema query"))?;

        // Use arrow-odbc to infer the schema
        let reader = OdbcReaderBuilder::new()
            .with_max_bytes_per_batch(config.batch_size)
            .build(cursor)
            .map_err(|e| AbapError::ArrowOdbc(format!("Failed to create ODBC reader: {}", e)))?;

        let arrow_schema = reader.schema();

        // Apply SAP-specific type mappings and lowercase field names
        // This allows DataFusion's SQL parser to match fields without quotes
        let fields: Vec<Field> = arrow_schema
            .fields()
            .iter()
            .map(|field| {
                let mapped_field = apply_sap_type_mapping(field.as_ref());
                // Lowercase the field name for DataFusion compatibility
                Field::new(
                    mapped_field.name().to_lowercase(),
                    mapped_field.data_type().clone(),
                    mapped_field.is_nullable(),
                )
                .with_metadata(mapped_field.metadata().clone())
            })
            .collect();

        Ok(Schema::new(fields))
    })
    .await
    .map_err(|e| AbapError::internal(format!("Schema inference task failed: {}", e)))?
}

/// Apply SAP-specific semantic type mappings
///
/// SAP ABAP SQL exposes semantic types that need special handling:
/// - DATS (YYYYMMDD date string) -> Date32
/// - TIMS (HHMMSS time string) -> Time64(Microsecond) or Utf8
/// - CURR/QUAN (amounts with currency/unit) -> Decimal128
/// - NUMC (numeric text) -> Utf8
fn apply_sap_type_mapping(field: &Field) -> Field {
    let data_type = match field.data_type() {
        // Map string-based dates to proper Date32
        DataType::Utf8 | DataType::LargeUtf8 => {
            if is_dats_field(field.name()) {
                DataType::Date32
            } else if is_tims_field(field.name()) {
                // Keep as Utf8 for now; could parse to Time64
                DataType::Utf8
            } else {
                field.data_type().clone()
            }
        }
        // Preserve other types
        dt => dt.clone(),
    };

    Field::new(field.name(), data_type, field.is_nullable()).with_metadata(field.metadata().clone())
}

/// Check if field name suggests DATS semantic type
fn is_dats_field(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with("date")
        || lower.ends_with("datum")
        || lower.contains("_dat_")
        || lower.starts_with("dat_")
}

/// Check if field name suggests TIMS semantic type
fn is_tims_field(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with("time") || lower.ends_with("zeit") || lower.contains("_tim_")
}

/// Quote an identifier for use in SQL
///
/// ABAP SQL Services typically use double quotes for identifiers
pub fn quote_identifier(identifier: &str) -> String {
    // If already quoted, return as-is
    if identifier.starts_with('"') && identifier.ends_with('"') {
        return identifier.to_string();
    }

    // ABAP SQL ODBC driver is case-insensitive for unquoted identifiers
    // So we don't need to quote anything - just return as-is
    // The driver will match column names case-insensitively
    identifier.to_string()
}

/// Parse a fully qualified table name into schema and table components
pub fn parse_table_name(full_name: &str) -> (Option<String>, String) {
    if let Some(pos) = full_name.rfind('.') {
        let schema = full_name[..pos].to_string();
        let table = full_name[pos + 1..].to_string();
        (Some(schema), table)
    } else {
        (None, full_name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quote_identifier() {
        // With natural SQL support, all identifiers are returned unquoted
        // The ABAP SQL ODBC driver is case-insensitive for unquoted identifiers
        assert_eq!(quote_identifier("CUSTOMER"), "CUSTOMER");
        assert_eq!(quote_identifier("Customer"), "Customer");
        assert_eq!(quote_identifier("CUST_NAME"), "CUST_NAME");
        assert_eq!(quote_identifier("cust-name"), "cust-name");
        assert_eq!(quote_identifier("\"QUOTED\""), "\"QUOTED\"");
    }

    #[test]
    fn test_parse_table_name() {
        assert_eq!(
            parse_table_name("SCHEMA.TABLE"),
            (Some("SCHEMA".to_string()), "TABLE".to_string())
        );
        assert_eq!(parse_table_name("TABLE"), (None, "TABLE".to_string()));
        assert_eq!(
            parse_table_name("CAT.SCHEMA.TABLE"),
            (Some("CAT.SCHEMA".to_string()), "TABLE".to_string())
        );
    }

    #[test]
    fn test_is_dats_field() {
        assert!(is_dats_field("CREATED_DATE"));
        assert!(is_dats_field("DATUM"));
        assert!(is_dats_field("POSTING_DAT_FIELD"));
        assert!(!is_dats_field("CUSTOMER_ID"));
    }

    #[test]
    fn test_is_tims_field() {
        assert!(is_tims_field("CREATED_TIME"));
        assert!(is_tims_field("ZEIT"));
        assert!(is_tims_field("START_TIM_FIELD"));
        assert!(!is_tims_field("TIMEOUT"));
    }
}
