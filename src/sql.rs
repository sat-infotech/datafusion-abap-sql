//! SQL generation and expression translation for ABAP SQL dialect

use crate::error::{AbapError, Result};
use crate::schema::quote_identifier;
use arrow_schema::DataType;
use datafusion::logical_expr::{BinaryExpr, Expr, LogicalPlan, Operator};
use datafusion::scalar::ScalarValue;
use datafusion_expr::expr::{AggregateFunction, Exists, InSubquery, WindowFunction};
use datafusion_expr::{WindowFrame, WindowFrameBound, WindowFrameUnits};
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

        Expr::ScalarFunction(func) => {
            // Map DataFusion scalar function to SAP HANA function
            let func_name = map_scalar_function_name(func.name())?;

            // Convert arguments
            let args: Result<Vec<String>> = func.args.iter().map(expr_to_sql).collect();
            let args = args?;

            Ok(format!("{}({})", func_name, args.join(", ")))
        }

        Expr::AggregateFunction(agg) => {
            // Generate SQL for aggregate functions
            aggregate_to_sql(agg)
        }

        Expr::WindowFunction(window) => {
            // Generate SQL for window functions
            window_to_sql(window)
        }

        Expr::ScalarSubquery(subquery) => {
            // Generate SQL for scalar subquery
            subquery_to_sql(&subquery.subquery)
        }

        Expr::InSubquery(in_subquery) => {
            // Generate SQL for IN subquery
            in_subquery_to_sql(in_subquery)
        }

        Expr::Exists(exists) => {
            // Generate SQL for EXISTS subquery
            exists_to_sql(exists)
        }

        Expr::Alias(alias) => {
            // Handle aliased expressions
            expr_to_sql(&alias.expr)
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

/// Map DataFusion scalar function names to SAP HANA function names
fn map_scalar_function_name(df_name: &str) -> Result<&'static str> {
    // Normalize to lowercase for case-insensitive matching
    let name_lower = df_name.to_lowercase();

    match name_lower.as_str() {
        // String functions (Tier 1)
        "upper" => Ok("UPPER"),
        "lower" => Ok("LOWER"),
        "trim" => Ok("TRIM"),
        "ltrim" => Ok("LTRIM"),
        "rtrim" => Ok("RTRIM"),
        "length" | "char_length" | "character_length" => Ok("LENGTH"),
        "substring" | "substr" => Ok("SUBSTRING"),
        "concat" => Ok("CONCAT"),

        // String functions (Tier 2)
        "concat_ws" => Ok("CONCAT_WS"),
        "replace" => Ok("REPLACE"),
        "left" => Ok("LEFT"),
        "right" => Ok("RIGHT"),
        "lpad" => Ok("LPAD"),
        "rpad" => Ok("RPAD"),
        "position" | "strpos" => Ok("LOCATE"),

        // Numeric functions (Tier 1)
        "abs" => Ok("ABS"),
        "round" => Ok("ROUND"),
        "ceil" | "ceiling" => Ok("CEIL"),
        "floor" => Ok("FLOOR"),
        "power" | "pow" => Ok("POWER"),
        "sqrt" => Ok("SQRT"),
        "sign" => Ok("SIGN"),
        "mod" | "modulo" => Ok("MOD"),

        // Numeric functions (Tier 2)
        "trunc" | "truncate" => Ok("TRUNC"),
        "exp" => Ok("EXP"),
        "ln" | "log" => Ok("LN"),
        "log10" => Ok("LOG10"),

        // Date/Time functions
        "current_date" => Ok("CURRENT_DATE"),
        "current_time" => Ok("CURRENT_TIME"),
        "current_timestamp" | "now" => Ok("CURRENT_TIMESTAMP"),
        "extract" | "date_part" => Ok("EXTRACT"),
        "year" => Ok("YEAR"),
        "month" => Ok("MONTH"),
        "day" => Ok("DAY"),
        "hour" => Ok("HOUR"),
        "minute" => Ok("MINUTE"),
        "second" => Ok("SECOND"),
        "date_trunc" => Ok("DATE_TRUNC"),
        "add_months" => Ok("ADD_MONTHS"),

        // Conditional functions
        "coalesce" => Ok("COALESCE"),
        "nullif" => Ok("NULLIF"),
        "ifnull" | "nvl" => Ok("IFNULL"),

        // Type conversion
        "to_char" => Ok("TO_VARCHAR"),
        "to_date" => Ok("TO_DATE"),
        "to_timestamp" => Ok("TO_TIMESTAMP"),
        "to_number" => Ok("TO_NUMBER"),

        // Not supported
        _ => Err(AbapError::sql_generation(format!(
            "Scalar function '{}' not supported for pushdown to SAP HANA",
            df_name
        ))),
    }
}

/// Convert aggregate function to SQL
fn aggregate_to_sql(agg: &AggregateFunction) -> Result<String> {
    let func_name = agg.func.name().to_uppercase();

    // Get function arguments
    let args = &agg.params.args;
    let distinct = agg.params.distinct;

    match func_name.as_str() {
        "COUNT" => {
            if args.is_empty() {
                // COUNT(*)
                Ok("COUNT(*)".to_string())
            } else if args.len() == 1 {
                let arg_sql = expr_to_sql(&args[0])?;
                if distinct {
                    Ok(format!("COUNT(DISTINCT {})", arg_sql))
                } else {
                    Ok(format!("COUNT({})", arg_sql))
                }
            } else {
                Err(AbapError::sql_generation(
                    "COUNT expects 0 or 1 argument".to_string(),
                ))
            }
        }
        "SUM" | "AVG" | "MIN" | "MAX" | "MEDIAN" | "STDDEV" | "STDDEV_SAMP" | "STDDEV_POP"
        | "VAR" | "VAR_SAMP" | "VAR_POP" | "VARIANCE" => {
            if args.len() != 1 {
                return Err(AbapError::sql_generation(format!(
                    "{} expects exactly 1 argument",
                    func_name
                )));
            }
            let arg_sql = expr_to_sql(&args[0])?;

            // Map to SAP HANA function names
            let hana_func = match func_name.as_str() {
                "STDDEV" | "STDDEV_SAMP" => "STDDEV",
                "STDDEV_POP" => "STDDEV_POP",
                "VAR" | "VAR_SAMP" | "VARIANCE" => "VAR_SAMP",
                "VAR_POP" => "VAR_POP",
                _ => func_name.as_str(),
            };

            if distinct {
                Ok(format!("{}(DISTINCT {})", hana_func, arg_sql))
            } else {
                Ok(format!("{}({})", hana_func, arg_sql))
            }
        }
        "APPROX_DISTINCT" | "APPROX_COUNT_DISTINCT" => {
            if args.len() != 1 {
                return Err(AbapError::sql_generation(
                    "APPROX_DISTINCT expects exactly 1 argument".to_string(),
                ));
            }
            let arg_sql = expr_to_sql(&args[0])?;
            // SAP HANA uses APPROX_COUNT_DISTINCT
            Ok(format!("APPROX_COUNT_DISTINCT({})", arg_sql))
        }
        _ => Err(AbapError::sql_generation(format!(
            "Aggregate function '{}' not supported for pushdown",
            func_name
        ))),
    }
}

/// Convert window function to SQL
fn window_to_sql(window: &WindowFunction) -> Result<String> {
    let func_name = window.fun.name().to_uppercase();
    let params = &window.params;

    // Build function call
    let mut sql = String::new();

    // Handle different window function types
    match func_name.as_str() {
        // Ranking functions
        "ROW_NUMBER" => {
            sql.push_str("ROW_NUMBER()");
        }
        "RANK" => {
            sql.push_str("RANK()");
        }
        "DENSE_RANK" => {
            sql.push_str("DENSE_RANK()");
        }
        "PERCENT_RANK" => {
            sql.push_str("PERCENT_RANK()");
        }
        "CUME_DIST" => {
            sql.push_str("CUME_DIST()");
        }
        "NTILE" => {
            if params.args.len() != 1 {
                return Err(AbapError::sql_generation(
                    "NTILE expects exactly 1 argument".to_string(),
                ));
            }
            let arg_sql = expr_to_sql(&params.args[0])?;
            write!(sql, "NTILE({})", arg_sql).unwrap();
        }
        // Value functions
        "LAG" | "LEAD" => {
            if params.args.is_empty() || params.args.len() > 3 {
                return Err(AbapError::sql_generation(format!(
                    "{} expects 1-3 arguments",
                    func_name
                )));
            }
            write!(sql, "{}(", func_name).unwrap();
            for (i, arg) in params.args.iter().enumerate() {
                if i > 0 {
                    sql.push_str(", ");
                }
                sql.push_str(&expr_to_sql(arg)?);
            }
            sql.push(')');
        }
        "FIRST_VALUE" | "LAST_VALUE" => {
            if params.args.len() != 1 {
                return Err(AbapError::sql_generation(format!(
                    "{} expects exactly 1 argument",
                    func_name
                )));
            }
            let arg_sql = expr_to_sql(&params.args[0])?;
            write!(sql, "{}({})", func_name, arg_sql).unwrap();
        }
        "NTH_VALUE" => {
            if params.args.len() != 2 {
                return Err(AbapError::sql_generation(
                    "NTH_VALUE expects exactly 2 arguments".to_string(),
                ));
            }
            let arg1_sql = expr_to_sql(&params.args[0])?;
            let arg2_sql = expr_to_sql(&params.args[1])?;
            write!(sql, "NTH_VALUE({}, {})", arg1_sql, arg2_sql).unwrap();
        }
        // Aggregate functions used as window functions
        "SUM" | "AVG" | "MIN" | "MAX" | "COUNT" => {
            if params.args.is_empty() {
                // COUNT(*)
                if func_name == "COUNT" {
                    sql.push_str("COUNT(*)");
                } else {
                    return Err(AbapError::sql_generation(format!(
                        "{} requires arguments",
                        func_name
                    )));
                }
            } else if params.args.len() == 1 {
                let arg_sql = expr_to_sql(&params.args[0])?;
                if params.distinct {
                    write!(sql, "{}(DISTINCT {})", func_name, arg_sql).unwrap();
                } else {
                    write!(sql, "{}({})", func_name, arg_sql).unwrap();
                }
            } else {
                return Err(AbapError::sql_generation(format!(
                    "{} expects 0 or 1 argument",
                    func_name
                )));
            }
        }
        _ => {
            return Err(AbapError::sql_generation(format!(
                "Window function '{}' not supported for pushdown",
                func_name
            )));
        }
    }

    // Add OVER clause
    sql.push_str(" OVER (");

    // Add PARTITION BY
    if !params.partition_by.is_empty() {
        sql.push_str("PARTITION BY ");
        for (i, expr) in params.partition_by.iter().enumerate() {
            if i > 0 {
                sql.push_str(", ");
            }
            sql.push_str(&expr_to_sql(expr)?);
        }
    }

    // Add ORDER BY
    if !params.order_by.is_empty() {
        if !params.partition_by.is_empty() {
            sql.push(' ');
        }
        sql.push_str("ORDER BY ");
        for (i, sort) in params.order_by.iter().enumerate() {
            if i > 0 {
                sql.push_str(", ");
            }
            sql.push_str(&expr_to_sql(&sort.expr)?);
            if !sort.asc {
                sql.push_str(" DESC");
            }
            if sort.nulls_first {
                sql.push_str(" NULLS FIRST");
            }
        }
    }

    // Add window frame
    if params.window_frame.units != WindowFrameUnits::Range
        || params.window_frame.start_bound != WindowFrameBound::Preceding(ScalarValue::UInt64(None))
        || params.window_frame.end_bound != WindowFrameBound::CurrentRow
    {
        // Only add frame clause if it's not the default
        if !params.partition_by.is_empty() || !params.order_by.is_empty() {
            sql.push(' ');
        }
        sql.push_str(&window_frame_to_sql(&params.window_frame)?);
    }

    sql.push(')');

    Ok(sql)
}

/// Convert window frame to SQL
fn window_frame_to_sql(frame: &WindowFrame) -> Result<String> {
    let mut sql = String::new();

    // Frame units (ROWS, RANGE, or GROUPS)
    match frame.units {
        WindowFrameUnits::Rows => sql.push_str("ROWS"),
        WindowFrameUnits::Range => sql.push_str("RANGE"),
        WindowFrameUnits::Groups => sql.push_str("GROUPS"),
    }

    sql.push_str(" BETWEEN ");

    // Start bound
    sql.push_str(&window_frame_bound_to_sql(&frame.start_bound)?);

    sql.push_str(" AND ");

    // End bound
    sql.push_str(&window_frame_bound_to_sql(&frame.end_bound)?);

    Ok(sql)
}

/// Convert window frame bound to SQL
fn window_frame_bound_to_sql(bound: &WindowFrameBound) -> Result<String> {
    match bound {
        WindowFrameBound::CurrentRow => Ok("CURRENT ROW".to_string()),
        WindowFrameBound::Preceding(value) => match value {
            ScalarValue::UInt64(Some(n)) => Ok(format!("{} PRECEDING", n)),
            ScalarValue::UInt64(None) => Ok("UNBOUNDED PRECEDING".to_string()),
            _ => Ok("UNBOUNDED PRECEDING".to_string()),
        },
        WindowFrameBound::Following(value) => match value {
            ScalarValue::UInt64(Some(n)) => Ok(format!("{} FOLLOWING", n)),
            ScalarValue::UInt64(None) => Ok("UNBOUNDED FOLLOWING".to_string()),
            _ => Ok("UNBOUNDED FOLLOWING".to_string()),
        },
    }
}

/// Check if a LogicalPlan only references ABAP tables
fn is_plan_pushable(plan: &LogicalPlan) -> bool {
    match plan {
        LogicalPlan::TableScan(scan) => {
            // Check if table name contains "abap."
            scan.table_name.to_string().contains("abap.")
        }
        LogicalPlan::Filter(filter) => is_plan_pushable(&filter.input),
        LogicalPlan::Projection(projection) => is_plan_pushable(&projection.input),
        LogicalPlan::Aggregate(aggregate) => is_plan_pushable(&aggregate.input),
        LogicalPlan::Limit(limit) => is_plan_pushable(&limit.input),
        LogicalPlan::Window(window) => is_plan_pushable(&window.input),
        LogicalPlan::SubqueryAlias(alias) => is_plan_pushable(&alias.input),
        _ => false,
    }
}

/// Convert a LogicalPlan to SQL (for subqueries)
fn plan_to_sql(plan: &LogicalPlan) -> Result<String> {
    // First check if the plan is pushable
    if !is_plan_pushable(plan) {
        return Err(AbapError::sql_generation(
            "Subquery references non-ABAP tables".to_string(),
        ));
    }

    match plan {
        LogicalPlan::TableScan(scan) => {
            // Simple table scan
            let table_name = scan.table_name.table();

            // Get projection columns
            let schema = scan.source.schema();
            let projections: Vec<String> = if let Some(projection) = &scan.projection {
                projection
                    .iter()
                    .map(|&idx| {
                        let field = schema.field(idx);
                        quote_identifier(field.name())
                    })
                    .collect()
            } else {
                vec!["*".to_string()]
            };

            // Build SELECT statement
            let mut sql = format!(
                "SELECT {} FROM {}",
                projections.join(", "),
                quote_identifier(table_name)
            );

            // Add filters if any
            if !scan.filters.is_empty() {
                let filter_sqls: Result<Vec<String>> =
                    scan.filters.iter().map(expr_to_sql).collect();
                sql.push_str(&format!(" WHERE {}", filter_sqls?.join(" AND ")));
            }

            Ok(sql)
        }
        LogicalPlan::Filter(filter) => {
            // Filter on subquery
            let input_sql = plan_to_sql(&filter.input)?;
            let filter_sql = expr_to_sql(&filter.predicate)?;

            // Wrap in subquery with filter
            Ok(format!(
                "SELECT * FROM ({}) WHERE {}",
                input_sql, filter_sql
            ))
        }
        LogicalPlan::Projection(projection) => {
            // Projection
            let input_sql = plan_to_sql(&projection.input)?;

            let proj_sqls: Result<Vec<String>> = projection
                .expr
                .iter()
                .map(|e| {
                    let sql = expr_to_sql(e)?;
                    // Handle aliases
                    if let Expr::Alias(alias) = e {
                        Ok(format!(
                            "{} AS {}",
                            expr_to_sql(&alias.expr)?,
                            quote_identifier(&alias.name)
                        ))
                    } else {
                        Ok(sql)
                    }
                })
                .collect();

            Ok(format!(
                "SELECT {} FROM ({})",
                proj_sqls?.join(", "),
                input_sql
            ))
        }
        LogicalPlan::Aggregate(aggregate) => {
            // Aggregate subquery
            let input_sql = plan_to_sql(&aggregate.input)?;

            let mut projections = Vec::new();

            // Add GROUP BY columns
            for group_expr in &aggregate.group_expr {
                projections.push(expr_to_sql(group_expr)?);
            }

            // Add aggregate expressions
            for aggr_expr in &aggregate.aggr_expr {
                projections.push(expr_to_sql(aggr_expr)?);
            }

            let mut sql = format!("SELECT {} FROM ({})", projections.join(", "), input_sql);

            // Add GROUP BY
            if !aggregate.group_expr.is_empty() {
                let group_sqls: Result<Vec<String>> =
                    aggregate.group_expr.iter().map(expr_to_sql).collect();
                sql.push_str(&format!(" GROUP BY {}", group_sqls?.join(", ")));
            }

            Ok(sql)
        }
        LogicalPlan::Limit(limit) => {
            // LIMIT subquery
            let input_sql = plan_to_sql(&limit.input)?;

            let mut sql = format!("SELECT * FROM ({})", input_sql);

            // Handle LIMIT and OFFSET
            if let Some(fetch_expr) = &limit.fetch {
                let fetch_sql = expr_to_sql(fetch_expr)?;

                if let Some(skip_expr) = &limit.skip {
                    let skip_sql = expr_to_sql(skip_expr)?;
                    sql.push_str(&format!(" LIMIT {} OFFSET {}", fetch_sql, skip_sql));
                } else {
                    sql.push_str(&format!(" LIMIT {}", fetch_sql));
                }
            } else if let Some(skip_expr) = &limit.skip {
                // Just OFFSET without LIMIT
                let skip_sql = expr_to_sql(skip_expr)?;
                sql.push_str(&format!(" OFFSET {}", skip_sql));
            }

            Ok(sql)
        }
        LogicalPlan::SubqueryAlias(alias) => {
            // SubqueryAlias represents CTEs and aliased subqueries
            // For simple cases, just unwrap and process the input
            // The alias is used by the outer query context
            plan_to_sql(&alias.input)
        }
        _ => Err(AbapError::sql_generation(format!(
            "Subquery plan type not supported for pushdown: {:?}",
            plan
        ))),
    }
}

/// Convert a subquery to SQL
fn subquery_to_sql(subquery: &LogicalPlan) -> Result<String> {
    let sql = plan_to_sql(subquery)?;
    Ok(format!("({})", sql))
}

/// Convert IN subquery to SQL
fn in_subquery_to_sql(in_subquery: &InSubquery) -> Result<String> {
    let expr_sql = expr_to_sql(&in_subquery.expr)?;
    let subquery_sql = plan_to_sql(&in_subquery.subquery.subquery)?;

    if in_subquery.negated {
        Ok(format!("{} NOT IN ({})", expr_sql, subquery_sql))
    } else {
        Ok(format!("{} IN ({})", expr_sql, subquery_sql))
    }
}

/// Convert EXISTS subquery to SQL
fn exists_to_sql(exists: &Exists) -> Result<String> {
    let subquery_sql = plan_to_sql(&exists.subquery.subquery)?;

    if exists.negated {
        Ok(format!("NOT EXISTS ({})", subquery_sql))
    } else {
        Ok(format!("EXISTS ({})", subquery_sql))
    }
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
    group_by: Vec<String>,
    having: Vec<String>,
    limit: Option<usize>,
}

impl SelectBuilder {
    /// Create a new SELECT builder
    pub fn new(table: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            projections: vec![],
            filters: vec![],
            group_by: vec![],
            having: vec![],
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

    /// Add GROUP BY columns
    pub fn group_by(mut self, columns: Vec<String>) -> Self {
        self.group_by = columns;
        self
    }

    /// Add a HAVING expression
    pub fn having(mut self, having_sql: String) -> Self {
        self.having.push(having_sql);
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

        // GROUP BY clause
        if !self.group_by.is_empty() {
            write!(sql, " GROUP BY {}", self.group_by.join(", ")).unwrap();
        }

        // HAVING clause
        if !self.having.is_empty() {
            write!(sql, " HAVING {}", self.having.join(" AND ")).unwrap();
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
    fn test_select_builder_with_having() {
        let sql = SelectBuilder::new("SALES")
            .project(vec!["Country".to_string(), "COUNT(*) as cnt".to_string()])
            .group_by(vec!["Country".to_string()])
            .having("COUNT(*) > 10".to_string())
            .build();

        assert!(sql.contains("SELECT Country, COUNT(*) as cnt"));
        assert!(sql.contains("FROM"));
        assert!(sql.contains("GROUP BY Country"));
        assert!(sql.contains("HAVING COUNT(*) > 10"));

        // Verify correct order: GROUP BY before HAVING
        let group_by_pos = sql.find("GROUP BY").unwrap();
        let having_pos = sql.find("HAVING").unwrap();
        assert!(
            group_by_pos < having_pos,
            "GROUP BY should come before HAVING"
        );
    }

    #[test]
    fn test_select_builder_with_where_and_having() {
        let sql = SelectBuilder::new("ORDERS")
            .project(vec![
                "Status".to_string(),
                "SUM(Amount) as total".to_string(),
            ])
            .filter("CreatedDate > '2024-01-01'".to_string())
            .group_by(vec!["Status".to_string()])
            .having("SUM(Amount) > 1000".to_string())
            .build();

        assert!(sql.contains("WHERE CreatedDate > '2024-01-01'"));
        assert!(sql.contains("GROUP BY Status"));
        assert!(sql.contains("HAVING SUM(Amount) > 1000"));

        // Verify correct order: WHERE, then GROUP BY, then HAVING
        let where_pos = sql.find("WHERE").unwrap();
        let group_by_pos = sql.find("GROUP BY").unwrap();
        let having_pos = sql.find("HAVING").unwrap();
        assert!(
            where_pos < group_by_pos,
            "WHERE should come before GROUP BY"
        );
        assert!(
            group_by_pos < having_pos,
            "GROUP BY should come before HAVING"
        );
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

    #[test]
    fn test_scalar_function_string() {
        // Test UPPER function
        // We test the mapping function directly
        assert_eq!(map_scalar_function_name("upper").unwrap(), "UPPER");
        assert_eq!(map_scalar_function_name("lower").unwrap(), "LOWER");
        assert_eq!(map_scalar_function_name("trim").unwrap(), "TRIM");
        assert_eq!(map_scalar_function_name("ltrim").unwrap(), "LTRIM");
        assert_eq!(map_scalar_function_name("rtrim").unwrap(), "RTRIM");
        assert_eq!(map_scalar_function_name("length").unwrap(), "LENGTH");
        assert_eq!(map_scalar_function_name("char_length").unwrap(), "LENGTH");
        assert_eq!(map_scalar_function_name("substring").unwrap(), "SUBSTRING");
        assert_eq!(map_scalar_function_name("substr").unwrap(), "SUBSTRING");
        assert_eq!(map_scalar_function_name("concat").unwrap(), "CONCAT");
        assert_eq!(map_scalar_function_name("replace").unwrap(), "REPLACE");
        assert_eq!(map_scalar_function_name("left").unwrap(), "LEFT");
        assert_eq!(map_scalar_function_name("right").unwrap(), "RIGHT");
        assert_eq!(map_scalar_function_name("position").unwrap(), "LOCATE");
        assert_eq!(map_scalar_function_name("strpos").unwrap(), "LOCATE");
    }

    #[test]
    fn test_scalar_function_numeric() {
        // Test numeric functions
        assert_eq!(map_scalar_function_name("abs").unwrap(), "ABS");
        assert_eq!(map_scalar_function_name("round").unwrap(), "ROUND");
        assert_eq!(map_scalar_function_name("ceil").unwrap(), "CEIL");
        assert_eq!(map_scalar_function_name("ceiling").unwrap(), "CEIL");
        assert_eq!(map_scalar_function_name("floor").unwrap(), "FLOOR");
        assert_eq!(map_scalar_function_name("power").unwrap(), "POWER");
        assert_eq!(map_scalar_function_name("pow").unwrap(), "POWER");
        assert_eq!(map_scalar_function_name("sqrt").unwrap(), "SQRT");
        assert_eq!(map_scalar_function_name("sign").unwrap(), "SIGN");
        assert_eq!(map_scalar_function_name("mod").unwrap(), "MOD");
        assert_eq!(map_scalar_function_name("trunc").unwrap(), "TRUNC");
        assert_eq!(map_scalar_function_name("exp").unwrap(), "EXP");
        assert_eq!(map_scalar_function_name("ln").unwrap(), "LN");
        assert_eq!(map_scalar_function_name("log").unwrap(), "LN");
        assert_eq!(map_scalar_function_name("log10").unwrap(), "LOG10");
    }

    #[test]
    fn test_scalar_function_datetime() {
        // Test date/time functions
        assert_eq!(
            map_scalar_function_name("current_date").unwrap(),
            "CURRENT_DATE"
        );
        assert_eq!(
            map_scalar_function_name("current_time").unwrap(),
            "CURRENT_TIME"
        );
        assert_eq!(
            map_scalar_function_name("current_timestamp").unwrap(),
            "CURRENT_TIMESTAMP"
        );
        assert_eq!(
            map_scalar_function_name("now").unwrap(),
            "CURRENT_TIMESTAMP"
        );
        assert_eq!(map_scalar_function_name("extract").unwrap(), "EXTRACT");
        assert_eq!(map_scalar_function_name("date_part").unwrap(), "EXTRACT");
        assert_eq!(map_scalar_function_name("year").unwrap(), "YEAR");
        assert_eq!(map_scalar_function_name("month").unwrap(), "MONTH");
        assert_eq!(map_scalar_function_name("day").unwrap(), "DAY");
        assert_eq!(map_scalar_function_name("hour").unwrap(), "HOUR");
        assert_eq!(map_scalar_function_name("minute").unwrap(), "MINUTE");
        assert_eq!(map_scalar_function_name("second").unwrap(), "SECOND");
    }

    #[test]
    fn test_scalar_function_conditional() {
        // Test conditional functions
        assert_eq!(map_scalar_function_name("coalesce").unwrap(), "COALESCE");
        assert_eq!(map_scalar_function_name("nullif").unwrap(), "NULLIF");
        assert_eq!(map_scalar_function_name("ifnull").unwrap(), "IFNULL");
        assert_eq!(map_scalar_function_name("nvl").unwrap(), "IFNULL");
    }

    #[test]
    fn test_scalar_function_conversion() {
        // Test type conversion functions
        assert_eq!(map_scalar_function_name("to_char").unwrap(), "TO_VARCHAR");
        assert_eq!(map_scalar_function_name("to_date").unwrap(), "TO_DATE");
        assert_eq!(
            map_scalar_function_name("to_timestamp").unwrap(),
            "TO_TIMESTAMP"
        );
        assert_eq!(map_scalar_function_name("to_number").unwrap(), "TO_NUMBER");
    }

    #[test]
    fn test_scalar_function_unsupported() {
        // Test unsupported function
        let result = map_scalar_function_name("some_random_udf");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("not supported"));
    }

    #[test]
    fn test_scalar_function_case_insensitive() {
        // Test case-insensitive matching
        assert_eq!(map_scalar_function_name("UPPER").unwrap(), "UPPER");
        assert_eq!(map_scalar_function_name("Upper").unwrap(), "UPPER");
        assert_eq!(map_scalar_function_name("uPPeR").unwrap(), "UPPER");
    }
}
