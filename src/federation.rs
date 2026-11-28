//! Federation support for multi-table ABAP SQL queries
//!
//! This module requires the `federation` feature to be enabled.

#![cfg(feature = "federation")]

use crate::connection::AbapConnectionPool;
use crate::error::{AbapError, Result};
use crate::exec::AbapExec;
use crate::schema::{infer_schema, quote_identifier};
use crate::table::AbapTableProvider;
use arrow::datatypes::SchemaRef;
use async_trait::async_trait;
use datafusion::datasource::TableProvider;
use datafusion::logical_expr::TableProviderFilterPushDown;
use datafusion_federation::sql::SQLTableSource;
use datafusion_federation::{FederatedTableProviderAdaptor, FederationProvider, SQLExecutor};
use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

/// SQL executor for ABAP SQL Services
///
/// This enables DataFusion Federation to push down joins and aggregations
/// across multiple ABAP tables to SAP HANA
#[derive(Clone)]
pub struct AbapSQLExecutor {
    pool: AbapConnectionPool,
}

impl AbapSQLExecutor {
    /// Create a new ABAP SQL executor
    pub fn new(pool: AbapConnectionPool) -> Self {
        Self { pool }
    }
}

impl fmt::Debug for AbapSQLExecutor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbapSQLExecutor").finish()
    }
}

#[async_trait]
impl SQLExecutor for AbapSQLExecutor {
    fn name(&self) -> &str {
        "abap"
    }

    fn compute_context(&self) -> Option<String> {
        Some("abap".to_string())
    }

    fn execute(
        &self,
        sql: &str,
        schema: SchemaRef,
    ) -> std::result::Result<
        Arc<dyn datafusion::physical_plan::ExecutionPlan>,
        datafusion::error::DataFusionError,
    > {
        tracing::debug!("Federation executing ABAP SQL: {}", sql);

        let exec = AbapExec::new(sql.to_string(), schema, self.pool.clone());
        Ok(Arc::new(exec))
    }

    async fn table_names(
        &self,
    ) -> std::result::Result<Vec<String>, datafusion::error::DataFusionError> {
        // In a full implementation, this would query the ABAP metadata catalog
        // For now, return an empty list
        Ok(vec![])
    }

    async fn get_table_schema(
        &self,
        table_name: &str,
    ) -> std::result::Result<SchemaRef, datafusion::error::DataFusionError> {
        let schema = infer_schema(&self.pool, table_name)
            .await
            .map_err(|e| datafusion::error::DataFusionError::External(Box::new(e)))?;
        Ok(Arc::new(schema))
    }
}

/// Federation provider for ABAP SQL Services
///
/// This wraps the ABAP SQL executor and enables it to participate in
/// DataFusion's federation optimizer
pub struct AbapFederationProvider {
    executor: Arc<AbapSQLExecutor>,
}

impl AbapFederationProvider {
    /// Create a new ABAP federation provider
    pub fn new(pool: AbapConnectionPool) -> Self {
        Self {
            executor: Arc::new(AbapSQLExecutor::new(pool)),
        }
    }

    /// Get the SQL executor
    pub fn executor(&self) -> Arc<AbapSQLExecutor> {
        self.executor.clone()
    }
}

impl FederationProvider for AbapFederationProvider {
    fn name(&self) -> &str {
        "abap"
    }

    fn compute_context(&self) -> Option<String> {
        Some("abap".to_string())
    }

    fn executor(&self) -> Arc<dyn SQLExecutor> {
        self.executor.clone()
    }
}

/// Create a federated ABAP table provider
///
/// This wraps an AbapTableProvider with federation capabilities,
/// allowing multi-table joins and aggregations to be pushed down
pub async fn create_federated_table(
    table_name: String,
    pool: AbapConnectionPool,
) -> Result<Arc<dyn TableProvider>> {
    let base_provider = AbapTableProvider::try_new(table_name.clone(), pool.clone()).await?;
    let executor = Arc::new(AbapSQLExecutor::new(pool));

    let table_source = SQLTableSource::new_with_schema(
        executor.clone(),
        "abap".to_string(),
        quote_identifier(&table_name),
        base_provider.schema(),
    );

    let federated =
        FederatedTableProviderAdaptor::new_with_provider(Arc::new(base_provider), table_source);

    Ok(Arc::new(federated))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::AbapConnectionConfig;

    #[test]
    fn test_executor_creation() {
        let config = AbapConnectionConfig::new("DSN=test".to_string());
        let pool = AbapConnectionPool::try_new(config).unwrap();
        let executor = AbapSQLExecutor::new(pool);

        assert_eq!(executor.name(), "abap");
        assert_eq!(executor.compute_context(), Some("abap".to_string()));
    }

    #[test]
    fn test_federation_provider_creation() {
        let config = AbapConnectionConfig::new("DSN=test".to_string());
        let pool = AbapConnectionPool::try_new(config).unwrap();
        let provider = AbapFederationProvider::new(pool);

        assert_eq!(provider.name(), "abap");
        assert_eq!(provider.compute_context(), Some("abap".to_string()));
    }
}
