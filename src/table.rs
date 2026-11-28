//! TableProvider implementation for ABAP SQL tables

use crate::connection::AbapConnectionPool;
use crate::error::Result;
use crate::exec::AbapExec;
use crate::schema::{infer_schema, quote_identifier};
use crate::sql::{expr_to_sql, SelectBuilder};
use arrow::datatypes::SchemaRef;
use async_trait::async_trait;
use datafusion::catalog::Session;
use datafusion::catalog::TableProvider;
use datafusion::logical_expr::{Expr, TableProviderFilterPushDown, TableType};
use datafusion::physical_plan::ExecutionPlan;
use std::sync::Arc;

/// TableProvider for ABAP SQL tables and CDS views
#[derive(Debug)]
pub struct AbapTableProvider {
    /// Table name
    table_name: String,
    /// Arrow schema
    schema: SchemaRef,
    /// Connection pool
    pool: AbapConnectionPool,
}

impl AbapTableProvider {
    /// Create a new ABAP table provider
    pub async fn try_new(table_name: String, pool: AbapConnectionPool) -> Result<Self> {
        let schema = infer_schema(&pool, &table_name).await?;
        let schema = Arc::new(schema);

        Ok(Self {
            table_name,
            schema,
            pool,
        })
    }

    /// Create a new ABAP table provider with an explicit schema
    pub fn new_with_schema(
        table_name: String,
        schema: SchemaRef,
        pool: AbapConnectionPool,
    ) -> Self {
        Self {
            table_name,
            schema,
            pool,
        }
    }

    /// Get the table name
    pub fn table_name(&self) -> &str {
        &self.table_name
    }

    /// Check if an expression can be pushed down
    fn can_pushdown_expr(expr: &Expr) -> bool {
        match expr {
            Expr::Column(_) | Expr::Literal(..) => true,
            Expr::BinaryExpr(binary) => {
                Self::can_pushdown_expr(&binary.left) && Self::can_pushdown_expr(&binary.right)
            }
            Expr::IsNull(e) | Expr::IsNotNull(e) | Expr::Not(e) => Self::can_pushdown_expr(e),
            Expr::IsTrue(e) | Expr::IsFalse(e) => Self::can_pushdown_expr(e),
            Expr::Between(between) => {
                Self::can_pushdown_expr(&between.expr)
                    && Self::can_pushdown_expr(&between.low)
                    && Self::can_pushdown_expr(&between.high)
            }
            Expr::Like(like) => {
                Self::can_pushdown_expr(&like.expr) && Self::can_pushdown_expr(&like.pattern)
            }
            Expr::InList(in_list) => {
                Self::can_pushdown_expr(&in_list.expr)
                    && in_list.list.iter().all(Self::can_pushdown_expr)
            }
            Expr::Cast(cast) => Self::can_pushdown_expr(&cast.expr),
            Expr::Case(case) => {
                // Check base expression (if present)
                let base_ok = case
                    .expr
                    .as_ref()
                    .map(|e| Self::can_pushdown_expr(e))
                    .unwrap_or(true);

                // Check all WHEN and THEN expressions
                let when_then_ok = case.when_then_expr.iter().all(|(when, then)| {
                    Self::can_pushdown_expr(when) && Self::can_pushdown_expr(then)
                });

                // Check ELSE expression (if present)
                let else_ok = case
                    .else_expr
                    .as_ref()
                    .map(|e| Self::can_pushdown_expr(e))
                    .unwrap_or(true);

                base_ok && when_then_ok && else_ok
            }
            _ => false,
        }
    }

    /// Build SQL query with pushdown
    fn build_query(
        &self,
        projection: Option<&[usize]>,
        filters: &[&Expr],
        limit: Option<usize>,
    ) -> Result<String> {
        let mut builder = SelectBuilder::new(&self.table_name);

        // Handle projection
        if let Some(proj_indices) = projection {
            let columns: Vec<String> = proj_indices
                .iter()
                .map(|&i| quote_identifier(self.schema.field(i).name()))
                .collect();
            builder = builder.project(columns);
        }

        // Handle filters
        for filter in filters {
            match expr_to_sql(filter) {
                Ok(filter_sql) => {
                    builder = builder.filter(filter_sql);
                }
                Err(e) => {
                    tracing::warn!("Failed to convert filter to SQL: {}", e);
                }
            }
        }

        // Handle limit
        if let Some(limit) = limit {
            builder = builder.limit(limit);
        }

        Ok(builder.build())
    }
}

#[async_trait]
impl TableProvider for AbapTableProvider {
    fn schema(&self) -> SchemaRef {
        self.schema.clone()
    }

    fn table_type(&self) -> TableType {
        TableType::Base
    }

    fn supports_filters_pushdown(
        &self,
        filters: &[&Expr],
    ) -> datafusion::error::Result<Vec<TableProviderFilterPushDown>> {
        Ok(filters
            .iter()
            .map(|expr| {
                if Self::can_pushdown_expr(expr) {
                    TableProviderFilterPushDown::Exact
                } else {
                    TableProviderFilterPushDown::Unsupported
                }
            })
            .collect())
    }

    async fn scan(
        &self,
        _state: &dyn Session,
        projection: Option<&[usize]>,
        filters: &[Expr],
        limit: Option<usize>,
    ) -> datafusion::error::Result<Arc<dyn ExecutionPlan>> {
        // Separate pushable and non-pushable filters
        let filter_refs: Vec<&Expr> = filters.iter().collect();
        let pushable_filters: Vec<&Expr> = filter_refs
            .iter()
            .copied()
            .filter(|e| Self::can_pushdown_expr(e))
            .collect();

        // Build SQL with pushdown
        let sql = self
            .build_query(projection, &pushable_filters, limit)
            .map_err(|e| datafusion::error::DataFusionError::External(Box::new(e)))?;

        tracing::debug!("Generated ABAP SQL: {}", sql);

        // Determine result schema based on projection
        let result_schema = if let Some(proj_indices) = projection {
            let fields: Vec<_> = proj_indices
                .iter()
                .map(|&i| self.schema.field(i).clone())
                .collect();
            Arc::new(arrow::datatypes::Schema::new(fields))
        } else {
            self.schema.clone()
        };

        // Create execution plan
        let exec = AbapExec::new(sql, result_schema, self.pool.clone());

        Ok(Arc::new(exec))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use datafusion::logical_expr::{col, lit};

    #[test]
    fn test_can_pushdown_expr() {
        // Simple expressions
        assert!(AbapTableProvider::can_pushdown_expr(&col("id")));
        assert!(AbapTableProvider::can_pushdown_expr(&lit(42)));

        // Binary expressions
        assert!(AbapTableProvider::can_pushdown_expr(&col("id").eq(lit(42))));
        assert!(AbapTableProvider::can_pushdown_expr(
            &col("name").like(lit("A%"))
        ));

        // Null checks
        assert!(AbapTableProvider::can_pushdown_expr(&col("id").is_null()));
        assert!(AbapTableProvider::can_pushdown_expr(
            &col("id").is_not_null()
        ));

        // Complex expressions
        assert!(AbapTableProvider::can_pushdown_expr(
            &col("id").gt(lit(10)).and(col("status").eq(lit("active")))
        ));

        // Cast expressions
        use arrow_schema::DataType;
        use datafusion::logical_expr::Cast;
        use std::sync::Arc;

        let field = arrow_schema::Field::new("col", DataType::Utf8, true);
        let cast = Cast {
            expr: Box::new(col("id")),
            field: Arc::new(field),
        };
        let cast_expr = Expr::Cast(cast);
        assert!(AbapTableProvider::can_pushdown_expr(&cast_expr));
    }

    #[test]
    fn test_can_pushdown_case_expr() {
        use datafusion::logical_expr::{lit, Case};

        // Simple searched CASE
        let case = Case {
            expr: None,
            when_then_expr: vec![(
                Box::new(col("Status").eq(lit("ACTIVE"))),
                Box::new(lit("A")),
            )],
            else_expr: Some(Box::new(lit("U"))),
        };
        let case_expr = Expr::Case(case);
        assert!(AbapTableProvider::can_pushdown_expr(&case_expr));

        // Simple CASE with base expression
        let case_simple = Case {
            expr: Some(Box::new(col("Status"))),
            when_then_expr: vec![(Box::new(lit("ACTIVE")), Box::new(lit("A")))],
            else_expr: Some(Box::new(lit("U"))),
        };
        let case_simple_expr = Expr::Case(case_simple);
        assert!(AbapTableProvider::can_pushdown_expr(&case_simple_expr));

        // CASE without ELSE
        let case_no_else = Case {
            expr: None,
            when_then_expr: vec![(Box::new(col("Price").gt(lit(100))), Box::new(lit("HIGH")))],
            else_expr: None,
        };
        let case_no_else_expr = Expr::Case(case_no_else);
        assert!(AbapTableProvider::can_pushdown_expr(&case_no_else_expr));

        // Nested CASE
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
        let nested_case_expr = Expr::Case(outer_case);
        assert!(AbapTableProvider::can_pushdown_expr(&nested_case_expr));

        // CASE with complex conditions
        let case_complex = Case {
            expr: None,
            when_then_expr: vec![(
                Box::new(
                    col("Status")
                        .eq(lit("ACTIVE"))
                        .and(col("Balance").gt(lit(1000))),
                ),
                Box::new(lit("PREMIUM")),
            )],
            else_expr: Some(Box::new(lit("BASIC"))),
        };
        let case_complex_expr = Expr::Case(case_complex);
        assert!(AbapTableProvider::can_pushdown_expr(&case_complex_expr));
    }

    #[tokio::test]
    async fn test_table_provider_creation() {
        // This test would require a real ODBC connection
        // In practice, you'd use mocking or integration tests
    }
}
