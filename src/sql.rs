//! SQL generation and expression translation for ABAP SQL dialect

use crate::error::{AbapError, Result};
use crate::schema::quote_identifier;
use arrow_schema::DataType;
use datafusion::logical_expr::{BinaryExpr, Expr, Operator};
use datafusion::scalar::ScalarValue;
use std::fmt::Write;

/// Translate DataFusion expressions to ABAP SQL WHERE clause
pub fn expr_to_sql(expr: &Expr) -> Result<String> {
    match expr {
        Expr::Column(col) => Ok(quote_identifier(&col.name)),

        Expr::Literal(scalar, _metadata) => scalar_to_sql(scalar),

        Expr::BinaryExpr(BinaryExpr { left, op, right }) => {
            let left_sql = expr_to_sql(left)?;
            let right_sql = expr_to_sql(right)?;
            let op_sql = operator_to_sql(op)?;
            Ok(format!("{} {} {}", left_sql, op_sql, right_sql))
        }

        Expr::IsNull(expr) => {
            let sql = expr_to_sql(expr)?;
            Ok(format!("{} IS NULL", sql))
        }

        Expr::IsNotNull(expr) => {
            let sql = expr_to_sql(expr)?;
            Ok(format!("{} IS NOT NULL", sql))
        }

        Expr::Between(between) => {
            let expr_sql = expr_to_sql(&between.expr)?;
            let low_sql = expr_to_sql(&between.low)?;
            let high_sql = expr_to_sql(&between.high)?;
            if between.negated {
                Ok(format!(
                    "{} NOT BETWEEN {} AND {}",
                    expr_sql, low_sql, high_sql
                ))
            } else {
                Ok(format!("{} BETWEEN {} AND {}", expr_sql, low_sql, high_sql))
            }
        }

        Expr::Like(like) => {
            let expr_sql = expr_to_sql(&like.expr)?;
            let pattern_sql = expr_to_sql(&like.pattern)?;
            if like.negated {
                Ok(format!("{} NOT LIKE {}", expr_sql, pattern_sql))
            } else {
                Ok(format!("{} LIKE {}", expr_sql, pattern_sql))
            }
        }

        Expr::InList(in_list) => {
            let expr_sql = expr_to_sql(&in_list.expr)?;
            let list_sql: Result<Vec<String>> = in_list.list.iter().map(expr_to_sql).collect();
            let list_sql = list_sql?;
            if in_list.negated {
                Ok(format!("{} NOT IN ({})", expr_sql, list_sql.join(", ")))
            } else {
                Ok(format!("{} IN ({})", expr_sql, list_sql.join(", ")))
            }
        }

        Expr::Not(expr) => {
            let sql = expr_to_sql(expr)?;
            Ok(format!("NOT ({})", sql))
        }

        Expr::IsTrue(expr) => {
            let sql = expr_to_sql(expr)?;
            Ok(format!("{} = TRUE", sql))
        }

        Expr::IsFalse(expr) => {
            let sql = expr_to_sql(expr)?;
            Ok(format!("{} = FALSE", sql))
        }

        Expr::Cast(cast) => {
            let expr_sql = expr_to_sql(&cast.expr)?;
            // In DataFusion 56, Cast has a field which contains the data type
            let type_sql = datatype_to_sql(cast.field.data_type())?;
            Ok(format!("CAST({} AS {})", expr_sql, type_sql))
        }

        Expr::Case(case) => {
            let mut sql = String::from("CASE");

            // Optional base expression (for simple CASE)
            if let Some(expr) = &case.expr {
                sql.push(' ');
                sql.push_str(&expr_to_sql(expr)?);
            }

            // WHEN...THEN clauses
            for (when_expr, then_expr) in &case.when_then_expr {
                sql.push_str(" WHEN ");
                sql.push_str(&expr_to_sql(when_expr)?);
                sql.push_str(" THEN ");
                sql.push_str(&expr_to_sql(then_expr)?);
            }

            // Optional ELSE clause
            if let Some(else_expr) = &case.else_expr {
                sql.push_str(" ELSE ");
                sql.push_str(&expr_to_sql(else_expr)?);
            }

            sql.push_str(" END");
            Ok(sql)
        }

        _ => Err(AbapError::sql_generation(format!(
            "Unsupported expression for pushdown: {:?}",
            expr
        ))),
    }
}

/// Convert DataFusion operator to SQL
fn operator_to_sql(op: &Operator) -> Result<&'static str> {
    match op {
        Operator::Eq => Ok("="),
        Operator::NotEq => Ok("!="),
        Operator::Lt => Ok("<"),
        Operator::LtEq => Ok("<="),
        Operator::Gt => Ok(">"),
        Operator::GtEq => Ok(">="),
        Operator::Plus => Ok("+"),
        Operator::Minus => Ok("-"),
        Operator::Multiply => Ok("*"),
        Operator::Divide => Ok("/"),
        Operator::Modulo => Ok("MOD"),
        Operator::And => Ok("AND"),
        Operator::Or => Ok("OR"),
        _ => Err(AbapError::sql_generation(format!(
            "Unsupported operator: {:?}",
            op
        ))),
    }
}

/// Convert ScalarValue to SQL literal
fn scalar_to_sql(scalar: &ScalarValue) -> Result<String> {
    match scalar {
        ScalarValue::Null => Ok("NULL".to_string()),
        ScalarValue::Boolean(Some(b)) => Ok(if *b { "TRUE" } else { "FALSE" }.to_string()),
        ScalarValue::Boolean(None) => Ok("NULL".to_string()),
        ScalarValue::Int8(Some(v)) => Ok(v.to_string()),
        ScalarValue::Int16(Some(v)) => Ok(v.to_string()),
        ScalarValue::Int32(Some(v)) => Ok(v.to_string()),
        ScalarValue::Int64(Some(v)) => Ok(v.to_string()),
        ScalarValue::UInt8(Some(v)) => Ok(v.to_string()),
        ScalarValue::UInt16(Some(v)) => Ok(v.to_string()),
        ScalarValue::UInt32(Some(v)) => Ok(v.to_string()),
        ScalarValue::UInt64(Some(v)) => Ok(v.to_string()),
        ScalarValue::Float32(Some(v)) => Ok(format_float(*v)),
        ScalarValue::Float64(Some(v)) => Ok(format_float(*v)),
        ScalarValue::Utf8(Some(s)) | ScalarValue::LargeUtf8(Some(s)) => {
            Ok(format!("'{}'", s.replace('\'', "''")))
        }
        ScalarValue::Date32(Some(days)) => {
            // Convert days since epoch to DATE literal
            let date = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
                .unwrap()
                .checked_add_signed(chrono::Duration::days(*days as i64))
                .ok_or_else(|| AbapError::sql_generation("Invalid date value"))?;
            Ok(format!("DATE'{}'", date.format("%Y-%m-%d")))
        }
        ScalarValue::Date64(Some(millis)) => {
            let date = chrono::DateTime::from_timestamp_millis(*millis)
                .ok_or_else(|| AbapError::sql_generation("Invalid timestamp"))?
                .date_naive();
            Ok(format!("DATE'{}'", date.format("%Y-%m-%d")))
        }
        ScalarValue::TimestampSecond(Some(secs), _) => {
            let dt = chrono::DateTime::from_timestamp(*secs, 0)
                .ok_or_else(|| AbapError::sql_generation("Invalid timestamp"))?;
            Ok(format!("TIMESTAMP'{}'", dt.format("%Y-%m-%d %H:%M:%S")))
        }
        ScalarValue::TimestampMillisecond(Some(millis), _) => {
            let dt = chrono::DateTime::from_timestamp_millis(*millis)
                .ok_or_else(|| AbapError::sql_generation("Invalid timestamp"))?;
            Ok(format!("TIMESTAMP'{}'", dt.format("%Y-%m-%d %H:%M:%S.%3f")))
        }
        ScalarValue::TimestampMicrosecond(Some(micros), _) => {
            let dt = chrono::DateTime::from_timestamp_micros(*micros)
                .ok_or_else(|| AbapError::sql_generation("Invalid timestamp"))?;
            Ok(format!("TIMESTAMP'{}'", dt.format("%Y-%m-%d %H:%M:%S.%6f")))
        }
        ScalarValue::TimestampNanosecond(Some(nanos), _) => {
            let micros = nanos / 1000;
            let dt = chrono::DateTime::from_timestamp_micros(micros)
                .ok_or_else(|| AbapError::sql_generation("Invalid timestamp"))?;
            Ok(format!("TIMESTAMP'{}'", dt.format("%Y-%m-%d %H:%M:%S.%6f")))
        }
        ScalarValue::Decimal128(Some(val), _precision, scale) => {
            // Format decimal with proper scale
            let divisor = 10_i128.pow(*scale as u32);
            let int_part = val / divisor;
            let frac_part = (val % divisor).abs();
            if *scale > 0 {
                Ok(format!(
                    "{}.{:0width$}",
                    int_part,
                    frac_part,
                    width = *scale as usize
                ))
            } else {
                Ok(int_part.to_string())
            }
        }
        _ => Ok("NULL".to_string()),
    }
}

/// Format float values, avoiding scientific notation
fn format_float<F: std::fmt::Display>(f: F) -> String {
    format!("{}", f)
}

/// Convert Arrow DataType to SQL type name
fn datatype_to_sql(dt: &DataType) -> Result<&'static str> {
    match dt {
        DataType::Boolean => Ok("BOOLEAN"),
        DataType::Int8 | DataType::Int16 => Ok("SMALLINT"),
        DataType::Int32 => Ok("INTEGER"),
        DataType::Int64 => Ok("BIGINT"),
        DataType::Float32 => Ok("REAL"),
        DataType::Float64 => Ok("DOUBLE"),
        DataType::Utf8 | DataType::LargeUtf8 => Ok("NVARCHAR(5000)"),
        DataType::Date32 | DataType::Date64 => Ok("DATE"),
        DataType::Timestamp(_, _) => Ok("TIMESTAMP"),
        DataType::Decimal128(_, _) => Ok("DECIMAL"),
        _ => Err(AbapError::sql_generation(format!(
            "Unsupported data type for SQL cast: {:?}",
            dt
        ))),
    }
}

/// Build a SELECT statement with pushdown
pub struct SelectBuilder {
    table: String,
    projections: Vec<String>,
    filters: Vec<String>,
    limit: Option<usize>,
}

impl SelectBuilder {
    /// Create a new SELECT builder
    pub fn new(table: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            projections: vec![],
            filters: vec![],
            limit: None,
        }
    }

    /// Add projection columns
    pub fn project(mut self, columns: Vec<String>) -> Self {
        self.projections = columns;
        self
    }

    /// Add a filter expression
    pub fn filter(mut self, filter_sql: String) -> Self {
        self.filters.push(filter_sql);
        self
    }

    /// Set the limit
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }

    /// Build the SQL query
    pub fn build(self) -> String {
        let mut sql = String::new();

        // SELECT clause
        sql.push_str("SELECT ");
        if self.projections.is_empty() {
            sql.push('*');
        } else {
            sql.push_str(&self.projections.join(", "));
        }

        // FROM clause
        write!(sql, " FROM {}", quote_identifier(&self.table)).unwrap();

        // WHERE clause
        if !self.filters.is_empty() {
            write!(sql, " WHERE {}", self.filters.join(" AND ")).unwrap();
        }

        // LIMIT clause (using SAP HANA syntax)
        if let Some(limit) = self.limit {
            write!(sql, " LIMIT {}", limit).unwrap();
        }

        sql
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datafusion::logical_expr::col;

    #[test]
    fn test_select_builder() {
        let sql = SelectBuilder::new("CUSTOMERS")
            .project(vec!["ID".to_string(), "NAME".to_string()])
            .filter("COUNTRY = 'US'".to_string())
            .limit(100)
            .build();

        assert!(sql.contains("SELECT ID, NAME"));
        assert!(sql.contains("FROM CUSTOMERS"));
        assert!(sql.contains("WHERE COUNTRY = 'US'"));
        assert!(sql.contains("LIMIT 100"));
    }

    #[test]
    fn test_scalar_to_sql() {
        assert_eq!(scalar_to_sql(&ScalarValue::Int32(Some(42))).unwrap(), "42");
        assert_eq!(
            scalar_to_sql(&ScalarValue::Utf8(Some("test".to_string()))).unwrap(),
            "'test'"
        );
        assert_eq!(
            scalar_to_sql(&ScalarValue::Utf8(Some("it's".to_string()))).unwrap(),
            "'it''s'"
        );
        assert_eq!(scalar_to_sql(&ScalarValue::Null).unwrap(), "NULL");
    }

    #[test]
    fn test_cast_expr_to_sql() {
        use arrow_schema::DataType;
        use datafusion::logical_expr::{Cast, Expr};
        use std::sync::Arc;

        // Create a cast expression: CAST(column AS VARCHAR)
        let field = arrow_schema::Field::new("col", DataType::Utf8, true);
        let cast = Cast {
            expr: Box::new(col("id")),
            field: Arc::new(field),
        };
        let expr = Expr::Cast(cast);

        let result = expr_to_sql(&expr).unwrap();
        assert!(result.contains("CAST"));
        assert!(result.contains("id"));
        assert!(result.contains("NVARCHAR"));
    }

    #[test]
    fn test_datatype_to_sql() {
        use arrow_schema::DataType;

        // Test common SAP/HANA types
        assert_eq!(datatype_to_sql(&DataType::Int32).unwrap(), "INTEGER");
        assert_eq!(datatype_to_sql(&DataType::Int64).unwrap(), "BIGINT");
        assert_eq!(datatype_to_sql(&DataType::Float64).unwrap(), "DOUBLE");
        assert_eq!(datatype_to_sql(&DataType::Utf8).unwrap(), "NVARCHAR(5000)");
        assert_eq!(datatype_to_sql(&DataType::Date32).unwrap(), "DATE");
        assert_eq!(
            datatype_to_sql(&DataType::Timestamp(
                arrow_schema::TimeUnit::Microsecond,
                None
            ))
            .unwrap(),
            "TIMESTAMP"
        );
        assert_eq!(
            datatype_to_sql(&DataType::Decimal128(18, 2)).unwrap(),
            "DECIMAL"
        );
        assert_eq!(datatype_to_sql(&DataType::Boolean).unwrap(), "BOOLEAN");
    }

    #[test]
    fn test_case_expr_searched() {
        use datafusion::logical_expr::{lit, Case, Expr};

        // Searched CASE: CASE WHEN Status = 'ACTIVE' THEN 'A' WHEN Status = 'INACTIVE' THEN 'I' ELSE 'U' END
        let case = Case {
            expr: None,
            when_then_expr: vec![
                (
                    Box::new(col("Status").eq(lit("ACTIVE"))),
                    Box::new(lit("A")),
                ),
                (
                    Box::new(col("Status").eq(lit("INACTIVE"))),
                    Box::new(lit("I")),
                ),
            ],
            else_expr: Some(Box::new(lit("U"))),
        };
        let expr = Expr::Case(case);

        let result = expr_to_sql(&expr).unwrap();
        // Expected: CASE WHEN "status" = 'ACTIVE' THEN 'A' WHEN "status" = 'INACTIVE' THEN 'I' ELSE 'U' END
        assert!(result.starts_with("CASE"));
        assert!(result.contains("WHEN"));
        // Column names are quoted and lowercased by DataFusion
        assert!(result.contains("\"status\""));
        assert!(result.contains("ACTIVE"));
        assert!(result.contains("THEN"));
        assert!(result.contains("'A'"));
        assert!(result.contains("INACTIVE"));
        assert!(result.contains("'I'"));
        assert!(result.contains("ELSE"));
        assert!(result.contains("'U'"));
        assert!(result.ends_with("END"));
    }

    #[test]
    fn test_case_expr_simple() {
        use datafusion::logical_expr::{lit, Case, Expr};

        // Simple CASE: CASE Status WHEN 'ACTIVE' THEN 'A' WHEN 'INACTIVE' THEN 'I' ELSE 'U' END
        let case = Case {
            expr: Some(Box::new(col("Status"))),
            when_then_expr: vec![
                (Box::new(lit("ACTIVE")), Box::new(lit("A"))),
                (Box::new(lit("INACTIVE")), Box::new(lit("I"))),
            ],
            else_expr: Some(Box::new(lit("U"))),
        };
        let expr = Expr::Case(case);

        let result = expr_to_sql(&expr).unwrap();
        // Expected: CASE "status" WHEN 'ACTIVE' THEN 'A' WHEN 'INACTIVE' THEN 'I' ELSE 'U' END
        assert!(result.starts_with("CASE"));
        // Column names are quoted and lowercased by DataFusion
        assert!(result.contains("\"status\""));
        assert!(result.contains("WHEN"));
        assert!(result.contains("'ACTIVE'"));
        assert!(result.contains("THEN"));
        assert!(result.contains("'A'"));
        assert!(result.contains("ELSE"));
        assert!(result.contains("'U'"));
        assert!(result.ends_with("END"));
    }

    #[test]
    fn test_case_expr_no_else() {
        use datafusion::logical_expr::{lit, Case, Expr};

        // CASE without ELSE: CASE WHEN Price > 100 THEN 'HIGH' WHEN Price > 50 THEN 'MEDIUM' END
        let case = Case {
            expr: None,
            when_then_expr: vec![
                (Box::new(col("Price").gt(lit(100))), Box::new(lit("HIGH"))),
                (Box::new(col("Price").gt(lit(50))), Box::new(lit("MEDIUM"))),
            ],
            else_expr: None,
        };
        let expr = Expr::Case(case);

        let result = expr_to_sql(&expr).unwrap();
        // Expected: CASE WHEN "price" > 100 THEN 'HIGH' WHEN "price" > 50 THEN 'MEDIUM' END
        assert!(result.starts_with("CASE"));
        assert!(result.contains("WHEN"));
        // Column names are quoted and lowercased by DataFusion
        assert!(result.contains("\"price\""));
        assert!(result.contains("100"));
        assert!(result.contains("THEN"));
        assert!(result.contains("'HIGH'"));
        assert!(result.contains("'MEDIUM'"));
        assert!(!result.contains("ELSE"));
        assert!(result.ends_with("END"));
    }

    #[test]
    fn test_case_expr_nested() {
        use datafusion::logical_expr::{lit, Case, Expr};

        // Nested CASE in THEN clause
        let inner_case = Case {
            expr: None,
            when_then_expr: vec![(Box::new(col("Quantity").gt(lit(10))), Box::new(lit("BULK")))],
            else_expr: Some(Box::new(lit("SINGLE"))),
        };

        let outer_case = Case {
            expr: None,
            when_then_expr: vec![(
                Box::new(col("Status").eq(lit("ACTIVE"))),
                Box::new(Expr::Case(inner_case)),
            )],
            else_expr: Some(Box::new(lit("UNKNOWN"))),
        };
        let expr = Expr::Case(outer_case);

        let result = expr_to_sql(&expr).unwrap();
        // Expected: CASE WHEN "status" = 'ACTIVE' THEN CASE WHEN "quantity" > 10 THEN 'BULK' ELSE 'SINGLE' END ELSE 'UNKNOWN' END
        assert!(result.starts_with("CASE"));
        // Column names are quoted and lowercased by DataFusion
        assert!(result.contains("\"status\""));
        assert!(result.contains("\"quantity\""));
        // Should contain nested CASE
        let case_count = result.matches("CASE").count();
        assert_eq!(
            case_count, 2,
            "Should have 2 CASE keywords (outer and inner)"
        );
        let end_count = result.matches("END").count();
        assert_eq!(end_count, 2, "Should have 2 END keywords (outer and inner)");
    }

    #[test]
    fn test_case_expr_with_complex_conditions() {
        use datafusion::logical_expr::{lit, Case, Expr};

        // CASE with complex WHEN conditions (AND/OR)
        let case = Case {
            expr: None,
            when_then_expr: vec![
                (
                    Box::new(
                        col("Status")
                            .eq(lit("ACTIVE"))
                            .and(col("Balance").gt(lit(1000))),
                    ),
                    Box::new(lit("PREMIUM")),
                ),
                (
                    Box::new(
                        col("Status")
                            .eq(lit("ACTIVE"))
                            .or(col("Status").eq(lit("PENDING"))),
                    ),
                    Box::new(lit("STANDARD")),
                ),
            ],
            else_expr: Some(Box::new(lit("BASIC"))),
        };
        let expr = Expr::Case(case);

        let result = expr_to_sql(&expr).unwrap();
        // Expected: CASE WHEN "status" = 'ACTIVE' AND "balance" > 1000 THEN 'PREMIUM' WHEN "status" = 'ACTIVE' OR "status" = 'PENDING' THEN 'STANDARD' ELSE 'BASIC' END
        assert!(result.contains("CASE"));
        // Column names are quoted and lowercased by DataFusion
        assert!(result.contains("\"status\""));
        assert!(result.contains("\"balance\""));
        assert!(result.contains("AND"));
        assert!(result.contains("OR"));
        assert!(result.contains("PREMIUM"));
        assert!(result.contains("STANDARD"));
        assert!(result.contains("BASIC"));
    }
}
