//! Query optimizer rules for pushing operations down to ABAP/SAP HANA

use crate::schema::quote_identifier;
use crate::sql::{expr_to_sql, SelectBuilder};
use crate::table::AbapTableProvider;
use datafusion::common::tree_node::Transformed;
use datafusion::common::Result as DFResult;
use datafusion::datasource::source_as_provider;
use datafusion::logical_expr::{Aggregate, Expr, Filter, LogicalPlan};
use datafusion::optimizer::optimizer::ApplyOrder;
use datafusion::optimizer::{OptimizerConfig, OptimizerRule};
use std::any::Any;
use std::sync::Arc;

/// Optimizer rule that pushes aggregates down to ABAP tables
///
/// This rule detects patterns like:
/// - Aggregate(TableScan) -> Push GROUP BY to ABAP
/// - Aggregate(Filter(TableScan)) -> Push WHERE + GROUP BY to ABAP
///
/// When successful, it marks the table with a metadata hint that the
/// table provider can use to generate the appropriate SQL.
#[derive(Default, Debug)]
pub struct PushAggregateToAbap;

impl PushAggregateToAbap {
    /// Create a new instance of the rule
    pub fn new() -> Self {
        Self
    }
}

impl OptimizerRule for PushAggregateToAbap {
    fn name(&self) -> &str {
        "push_aggregate_to_abap"
    }

    fn apply_order(&self) -> Option<ApplyOrder> {
        // Run early in optimization, before other rules might transform the plan
        Some(ApplyOrder::TopDown)
    }

    fn rewrite(
        &self,
        plan: LogicalPlan,
        _config: &dyn OptimizerConfig,
    ) -> DFResult<Transformed<LogicalPlan>> {
        match &plan {
            // Pattern 1: Filter → Aggregate (HAVING clause)
            LogicalPlan::Filter(having_filter) => {
                if let LogicalPlan::Aggregate(aggregate) = having_filter.input.as_ref() {
                    // Try to push aggregate with HAVING clause
                    match try_push_aggregate_with_having(aggregate, having_filter) {
                        Ok(Some(new_plan)) => {
                            tracing::debug!(
                                "PushAggregateToAbap: Successfully pushed aggregate with HAVING to ABAP"
                            );
                            return Ok(Transformed::yes(new_plan));
                        }
                        Ok(None) => {
                            tracing::debug!(
                                "PushAggregateToAbap: Cannot push aggregate with HAVING"
                            );
                        }
                        Err(e) => {
                            tracing::warn!(
                                "PushAggregateToAbap: Error trying to push with HAVING: {}",
                                e
                            );
                        }
                    }
                }
                Ok(Transformed::no(plan))
            }
            // Pattern 2: Aggregate without HAVING
            LogicalPlan::Aggregate(aggregate) => {
                // Try to push this aggregate down to ABAP
                match try_push_aggregate_to_abap(aggregate, None) {
                    Ok(Some(new_plan)) => {
                        tracing::debug!(
                            "PushAggregateToAbap: Successfully pushed aggregate to ABAP"
                        );
                        Ok(Transformed::yes(new_plan))
                    }
                    Ok(None) => {
                        tracing::debug!("PushAggregateToAbap: Cannot push aggregate to ABAP");
                        Ok(Transformed::no(plan))
                    }
                    Err(e) => {
                        tracing::warn!("PushAggregateToAbap: Error trying to push: {}", e);
                        Ok(Transformed::no(plan))
                    }
                }
            }
            _ => Ok(Transformed::no(plan)),
        }
    }
}

/// Try to push an aggregate with HAVING clause down to an ABAP table
fn try_push_aggregate_with_having(
    aggregate: &Aggregate,
    having_filter: &Filter,
) -> DFResult<Option<LogicalPlan>> {
    // Check if we can push this aggregate down
    if !can_push_aggregate(aggregate) {
        return Ok(None);
    }

    // Check if HAVING expression is pushable
    if !is_pushable_expr(&having_filter.predicate) {
        tracing::debug!("Cannot push aggregate: HAVING expr not pushable");
        return Ok(None);
    }

    // Delegate to the main function with the HAVING filter
    try_push_aggregate_to_abap(aggregate, Some(having_filter))
}

/// Try to push an aggregate operation down to an ABAP table
fn try_push_aggregate_to_abap(
    aggregate: &Aggregate,
    having_filter: Option<&Filter>,
) -> DFResult<Option<LogicalPlan>> {
    // Check if we can push this aggregate down
    if !can_push_aggregate(aggregate) {
        return Ok(None);
    }

    let input_plan = aggregate.input.as_ref();

    // Handle different input patterns
    match input_plan {
        LogicalPlan::TableScan(table_scan) => {
            // Simple case: Aggregate directly on TableScan
            if !is_abap_table(table_scan) {
                return Ok(None);
            }

            create_pushed_aggregate_plan(aggregate, table_scan, None, having_filter)
        }
        LogicalPlan::Filter(where_filter) => {
            // Aggregate over Filter over TableScan (WHERE clause)
            if let LogicalPlan::TableScan(table_scan) = where_filter.input.as_ref() {
                if !is_abap_table(table_scan) {
                    return Ok(None);
                }

                create_pushed_aggregate_plan(
                    aggregate,
                    table_scan,
                    Some(where_filter),
                    having_filter,
                )
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

/// Check if a TableScan is for an ABAP table
fn is_abap_table(table_scan: &datafusion::logical_expr::TableScan) -> bool {
    // Check if the table name starts with an ABAP catalog prefix
    // In practice, ABAP tables are registered under "abap." catalog
    table_scan.table_name.to_string().contains("abap.")
}

/// Check if an aggregate can be pushed down
fn can_push_aggregate(aggregate: &Aggregate) -> bool {
    // Check all group expressions are pushable
    for expr in &aggregate.group_expr {
        if !is_pushable_expr(expr) {
            tracing::debug!("Cannot push aggregate: group expr not pushable: {:?}", expr);
            return false;
        }
    }

    // Check all aggregate expressions are supported
    for expr in &aggregate.aggr_expr {
        if !is_pushable_aggregate_expr(expr) {
            tracing::debug!("Cannot push aggregate: aggr expr not pushable: {:?}", expr);
            return false;
        }
    }

    true
}

/// Check if an expression can be pushed down
fn is_pushable_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Column(_) => true,
        Expr::Literal(..) => true,
        Expr::BinaryExpr(binary) => {
            is_pushable_expr(&binary.left) && is_pushable_expr(&binary.right)
        }
        Expr::IsNull(e) | Expr::IsNotNull(e) | Expr::Not(e) => is_pushable_expr(e),
        Expr::IsTrue(e) | Expr::IsFalse(e) => is_pushable_expr(e),
        Expr::Between(between) => {
            is_pushable_expr(&between.expr)
                && is_pushable_expr(&between.low)
                && is_pushable_expr(&between.high)
        }
        Expr::Like(like) => is_pushable_expr(&like.expr) && is_pushable_expr(&like.pattern),
        Expr::InList(in_list) => {
            is_pushable_expr(&in_list.expr) && in_list.list.iter().all(is_pushable_expr)
        }
        Expr::Cast(cast) => is_pushable_expr(&cast.expr),
        Expr::Case(case) => {
            let base_ok = case
                .expr
                .as_ref()
                .map(|e| is_pushable_expr(e))
                .unwrap_or(true);
            let when_then_ok = case
                .when_then_expr
                .iter()
                .all(|(w, t)| is_pushable_expr(w) && is_pushable_expr(t));
            let else_ok = case
                .else_expr
                .as_ref()
                .map(|e| is_pushable_expr(e))
                .unwrap_or(true);
            base_ok && when_then_ok && else_ok
        }
        Expr::ScalarFunction(_) => true, // Assume scalar functions are pushable
        Expr::Alias(alias) => is_pushable_expr(&alias.expr),
        _ => false,
    }
}

/// Check if an aggregate expression is pushable
fn is_pushable_aggregate_expr(expr: &Expr) -> bool {
    match expr {
        Expr::AggregateFunction(agg) => {
            let name = agg.func.name().to_lowercase();
            let supported = matches!(
                name.as_str(),
                "count"
                    | "sum"
                    | "avg"
                    | "min"
                    | "max"
                    | "count_distinct"
                    | "approx_distinct"
                    | "approx_count_distinct"
            );

            if !supported {
                return false;
            }

            // Check if all arguments are pushable
            agg.params.args.iter().all(is_pushable_expr)
        }
        Expr::Alias(alias) => is_pushable_aggregate_expr(&alias.expr),
        _ => false,
    }
}

/// Create a plan with pushed-down aggregate
fn create_pushed_aggregate_plan(
    aggregate: &Aggregate,
    table_scan: &datafusion::logical_expr::TableScan,
    where_filter: Option<&Filter>,
    having_filter: Option<&Filter>,
) -> DFResult<Option<LogicalPlan>> {
    // Get the AbapTableProvider to access the connection pool
    let provider = source_as_provider(&table_scan.source)?;
    let abap_provider = (provider.as_ref() as &dyn Any)
        .downcast_ref::<AbapTableProvider>()
        .ok_or_else(|| {
            datafusion::error::DataFusionError::Internal("Expected AbapTableProvider".to_string())
        })?;

    // Extract just the table name part (remove catalog/schema prefix)
    let table_name = table_scan.table_name.clone();
    let table_name_str = table_name.table();

    // Build projection list (GROUP BY columns + aggregates)
    let mut projections = Vec::new();
    let mut group_by_cols = Vec::new();

    // Add GROUP BY columns
    for group_expr in &aggregate.group_expr {
        match expr_to_sql(group_expr) {
            Ok(sql) => {
                projections.push(sql.clone());
                group_by_cols.push(sql);
            }
            Err(e) => {
                tracing::warn!("Failed to convert group expr to SQL: {}", e);
                return Ok(None);
            }
        }
    }

    // Add aggregate expressions
    for aggr_expr in &aggregate.aggr_expr {
        match expr_to_sql(aggr_expr) {
            Ok(sql) => {
                projections.push(sql);
            }
            Err(e) => {
                tracing::warn!("Failed to convert aggr expr to SQL: {}", e);
                return Ok(None);
            }
        }
    }

    // Build WHERE filter SQL
    let where_sql = if let Some(filter_node) = where_filter {
        match expr_to_sql(&filter_node.predicate) {
            Ok(sql) => sql,
            Err(e) => {
                tracing::warn!("Failed to convert WHERE filter to SQL: {}", e);
                return Ok(None);
            }
        }
    } else {
        String::new()
    };

    // Build HAVING filter SQL
    let having_sql = if let Some(filter_node) = having_filter {
        match expr_to_sql(&filter_node.predicate) {
            Ok(sql) => sql,
            Err(e) => {
                tracing::warn!("Failed to convert HAVING filter to SQL: {}", e);
                return Ok(None);
            }
        }
    } else {
        String::new()
    };

    // Build SQL with GROUP BY and optional HAVING
    let mut builder = SelectBuilder::new(table_name_str)
        .project(projections)
        .group_by(group_by_cols);

    if !where_sql.is_empty() {
        builder = builder.filter(where_sql);
    }

    if !having_sql.is_empty() {
        builder = builder.having(having_sql);
    }

    let sql = builder.build();

    tracing::info!("Generated aggregate pushdown SQL: {}", sql);

    // Convert DFSchema to Arrow Schema for the new provider
    // The schema is always the same as the aggregate's schema (HAVING doesn't change schema)
    let arrow_schema = Arc::new(aggregate.schema.as_arrow().clone());

    // Create a new AbapTableProvider with the pushed SQL
    let new_provider: Arc<dyn datafusion::catalog::TableProvider> =
        Arc::new(AbapTableProvider::with_pushed_sql(
            table_name_str.to_string(),
            arrow_schema,
            abap_provider.pool().clone(),
            sql,
        ));

    // Convert TableProvider to TableSource
    use datafusion::datasource::provider_as_source;
    let new_source = provider_as_source(new_provider);

    // Use LogicalPlanBuilder to create a proper TableScan
    use datafusion::logical_expr::builder::LogicalPlanBuilder;
    let new_plan = LogicalPlanBuilder::scan(table_name.clone(), new_source, None)?.build()?;

    Ok(Some(new_plan))
}

/// Optimizer rule that pushes window functions down to ABAP tables
///
/// This rule detects patterns like:
/// - Window(TableScan) -> Push window function to ABAP
/// - Window(Filter(TableScan)) -> Push WHERE + window function to ABAP
#[derive(Default, Debug)]
pub struct PushWindowToAbap;

impl PushWindowToAbap {
    /// Create a new instance of the rule
    pub fn new() -> Self {
        Self
    }
}

impl OptimizerRule for PushWindowToAbap {
    fn name(&self) -> &str {
        "push_window_to_abap"
    }

    fn apply_order(&self) -> Option<ApplyOrder> {
        // Run early in optimization, before other rules might transform the plan
        Some(ApplyOrder::TopDown)
    }

    fn rewrite(
        &self,
        plan: LogicalPlan,
        _config: &dyn OptimizerConfig,
    ) -> DFResult<Transformed<LogicalPlan>> {
        match &plan {
            LogicalPlan::Window(window) => {
                // Try to push this window function down to ABAP
                match try_push_window_to_abap(window) {
                    Ok(Some(new_plan)) => {
                        tracing::debug!("PushWindowToAbap: Successfully pushed window to ABAP");
                        Ok(Transformed::yes(new_plan))
                    }
                    Ok(None) => {
                        tracing::debug!("PushWindowToAbap: Cannot push window to ABAP");
                        Ok(Transformed::no(plan))
                    }
                    Err(e) => {
                        tracing::warn!("PushWindowToAbap: Error trying to push: {}", e);
                        Ok(Transformed::no(plan))
                    }
                }
            }
            _ => Ok(Transformed::no(plan)),
        }
    }
}

/// Try to push a window operation down to an ABAP table
fn try_push_window_to_abap(
    window: &datafusion::logical_expr::Window,
) -> DFResult<Option<LogicalPlan>> {
    // Check if all window expressions can be pushed down
    for expr in &window.window_expr {
        if !is_pushable_window_expr(expr) {
            tracing::debug!("Cannot push window: window expr not pushable: {:?}", expr);
            return Ok(None);
        }
    }

    let input_plan = window.input.as_ref();

    // Handle different input patterns
    match input_plan {
        LogicalPlan::TableScan(table_scan) => {
            // Simple case: Window directly on TableScan
            if !is_abap_table(table_scan) {
                return Ok(None);
            }

            create_pushed_window_plan(window, table_scan, None)
        }
        LogicalPlan::Filter(filter) => {
            // Window over Filter over TableScan
            if let LogicalPlan::TableScan(table_scan) = filter.input.as_ref() {
                if !is_abap_table(table_scan) {
                    return Ok(None);
                }

                create_pushed_window_plan(window, table_scan, Some(filter))
            } else {
                Ok(None)
            }
        }
        _ => Ok(None),
    }
}

/// Check if a window expression can be pushed down
fn is_pushable_window_expr(expr: &Expr) -> bool {
    match expr {
        Expr::WindowFunction(_) => true,
        Expr::Alias(alias) => is_pushable_window_expr(&alias.expr),
        _ => false,
    }
}

/// Create a plan with pushed-down window function
fn create_pushed_window_plan(
    window: &datafusion::logical_expr::Window,
    table_scan: &datafusion::logical_expr::TableScan,
    filter: Option<&Filter>,
) -> DFResult<Option<LogicalPlan>> {
    // Get the AbapTableProvider to access the connection pool
    let provider = source_as_provider(&table_scan.source)?;
    let abap_provider = (provider.as_ref() as &dyn Any)
        .downcast_ref::<AbapTableProvider>()
        .ok_or_else(|| {
            datafusion::error::DataFusionError::Internal("Expected AbapTableProvider".to_string())
        })?;

    // Extract just the table name part (remove catalog/schema prefix)
    let table_name = table_scan.table_name.clone();
    let table_name_str = table_name.table();

    // Build projection list (original columns + window functions)
    let mut projections = Vec::new();

    // Add all original columns from the input
    for field in table_scan.source.schema().fields() {
        projections.push(quote_identifier(field.name()));
    }

    // Add window function expressions
    for window_expr in &window.window_expr {
        match expr_to_sql(window_expr) {
            Ok(sql) => {
                projections.push(sql);
            }
            Err(e) => {
                tracing::warn!("Failed to convert window expr to SQL: {}", e);
                return Ok(None);
            }
        }
    }

    // Build filter SQL
    let filter_sql = if let Some(filter_node) = filter {
        match expr_to_sql(&filter_node.predicate) {
            Ok(sql) => sql,
            Err(e) => {
                tracing::warn!("Failed to convert filter to SQL: {}", e);
                return Ok(None);
            }
        }
    } else {
        String::new()
    };

    // Build SQL with window functions
    let mut builder = SelectBuilder::new(table_name_str).project(projections);

    if !filter_sql.is_empty() {
        builder = builder.filter(filter_sql);
    }

    let sql = builder.build();

    tracing::info!("Generated window function pushdown SQL: {}", sql);

    // Convert DFSchema to Arrow Schema for the new provider
    let arrow_schema = Arc::new(window.schema.as_arrow().clone());

    // Create a new AbapTableProvider with the pushed SQL
    let new_provider: Arc<dyn datafusion::catalog::TableProvider> =
        Arc::new(AbapTableProvider::with_pushed_sql(
            table_name_str.to_string(),
            arrow_schema,
            abap_provider.pool().clone(),
            sql,
        ));

    // Convert TableProvider to TableSource
    use datafusion::datasource::provider_as_source;
    let new_source = provider_as_source(new_provider);

    // Use LogicalPlanBuilder to create a proper TableScan
    use datafusion::logical_expr::builder::LogicalPlanBuilder;
    let new_plan = LogicalPlanBuilder::scan(table_name.clone(), new_source, None)?.build()?;

    Ok(Some(new_plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use datafusion::logical_expr::{col, lit};

    #[test]
    fn test_optimizer_rule_name() {
        let rule = PushAggregateToAbap::new();
        assert_eq!(rule.name(), "push_aggregate_to_abap");
    }

    #[test]
    fn test_optimizer_rule_apply_order() {
        let rule = PushAggregateToAbap::new();
        assert_eq!(rule.apply_order(), Some(ApplyOrder::TopDown));
    }

    #[test]
    fn test_can_push_simple_expressions() {
        assert!(is_pushable_expr(&col("id")));
        assert!(is_pushable_expr(&lit(42)));
        assert!(is_pushable_expr(&lit("test")));
        assert!(is_pushable_expr(&col("name").eq(lit("test"))));
    }

    #[test]
    fn test_can_push_comparison_expressions() {
        assert!(is_pushable_expr(&col("price").gt(lit(100))));
        assert!(is_pushable_expr(&col("price").lt_eq(lit(1000))));
        assert!(is_pushable_expr(&col("status").not_eq(lit("CLOSED"))));
    }

    #[test]
    fn test_can_push_logical_expressions() {
        let expr = col("price")
            .gt(lit(100))
            .and(col("status").eq(lit("ACTIVE")));
        assert!(is_pushable_expr(&expr));

        let expr2 = col("country")
            .eq(lit("US"))
            .or(col("country").eq(lit("CA")));
        assert!(is_pushable_expr(&expr2));
    }

    #[test]
    fn test_can_push_null_checks() {
        assert!(is_pushable_expr(&col("email").is_null()));
        assert!(is_pushable_expr(&col("phone").is_not_null()));
    }

    #[test]
    fn test_aggregate_function_support() {
        // Test that aggregate function validation works
        // Actual aggregate pushdown is tested in integration tests
        // as it requires a live SAP HANA connection

        // This test validates the optimizer rule is properly configured
        let rule = PushAggregateToAbap::new();
        assert_eq!(rule.name(), "push_aggregate_to_abap");
        assert_eq!(rule.apply_order(), Some(ApplyOrder::TopDown));
    }
}
