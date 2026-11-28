//! Catalog and schema providers for ABAP SQL Services

use crate::connection::AbapConnectionPool;
use crate::error::{AbapError, Result};
#[cfg(feature = "federation")]
use crate::federation::create_federated_table;
#[cfg(not(feature = "federation"))]
use crate::table::AbapTableProvider;
use async_trait::async_trait;
use datafusion::catalog::schema::SchemaProvider;
use datafusion::catalog::{CatalogProvider, CatalogProviderList};
use datafusion::datasource::TableProvider;
use parking_lot::RwLock;
use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;

/// Catalog provider for ABAP SQL Services
///
/// This represents a connection to SAP S/4HANA and can contain multiple schemas
pub struct AbapCatalogProvider {
    pool: AbapConnectionPool,
    schemas: Arc<RwLock<HashMap<String, Arc<AbapSchemaProvider>>>>,
    default_schema_name: String,
}

impl AbapCatalogProvider {
    /// Create a new ABAP catalog provider
    pub async fn try_new(config: crate::connection::AbapConnectionConfig) -> Result<Self> {
        let pool = AbapConnectionPool::try_new(config)?;

        // Test the connection
        pool.test_connection().await?;

        let schemas = Arc::new(RwLock::new(HashMap::new()));
        let default_schema_name = "default".to_string();

        // Register default schema
        let default_schema = AbapSchemaProvider::new(default_schema_name.clone(), pool.clone());
        schemas
            .write()
            .insert(default_schema_name.clone(), Arc::new(default_schema));

        Ok(Self {
            pool,
            schemas,
            default_schema_name,
        })
    }

    /// Get the connection pool
    pub fn pool(&self) -> &AbapConnectionPool {
        &self.pool
    }

    /// Register a schema
    pub fn register_schema(&self, name: String, schema: Arc<AbapSchemaProvider>) {
        self.schemas.write().insert(name, schema);
    }

    /// Get or create a schema
    pub fn schema_or_create(&self, name: &str) -> Arc<dyn SchemaProvider> {
        let schemas = self.schemas.read();
        if let Some(schema) = schemas.get(name) {
            return schema.clone();
        }
        drop(schemas);

        // Create new schema
        let schema = Arc::new(AbapSchemaProvider::new(name.to_string(), self.pool.clone()));
        self.schemas
            .write()
            .insert(name.to_string(), schema.clone());
        schema
    }
}

impl CatalogProvider for AbapCatalogProvider {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn schema_names(&self) -> Vec<String> {
        self.schemas.read().keys().cloned().collect()
    }

    fn schema(&self, name: &str) -> Option<Arc<dyn SchemaProvider>> {
        self.schemas.read().get(name).map(|s| s.clone() as _)
    }
}

/// Schema provider for ABAP SQL Services
///
/// This represents a logical grouping of tables/views within an ABAP connection
pub struct AbapSchemaProvider {
    name: String,
    pool: AbapConnectionPool,
    tables: Arc<RwLock<HashMap<String, Arc<dyn TableProvider>>>>,
}

impl AbapSchemaProvider {
    /// Create a new ABAP schema provider
    pub fn new(name: String, pool: AbapConnectionPool) -> Self {
        Self {
            name,
            pool,
            tables: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Get the schema name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the connection pool
    pub fn pool(&self) -> &AbapConnectionPool {
        &self.pool
    }

    /// Register a table explicitly
    pub fn register_table(&self, name: String, table: Arc<dyn TableProvider>) -> Result<()> {
        self.tables.write().insert(name, table);
        Ok(())
    }

    /// Deregister a table
    pub fn deregister_table(&self, name: &str) -> Result<Option<Arc<dyn TableProvider>>> {
        Ok(self.tables.write().remove(name))
    }
}

#[async_trait]
impl SchemaProvider for AbapSchemaProvider {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn table_names(&self) -> Vec<String> {
        self.tables.read().keys().cloned().collect()
    }

    async fn table(&self, name: &str) -> datafusion::error::Result<Option<Arc<dyn TableProvider>>> {
        // Check if table is already registered
        {
            let tables = self.tables.read();
            if let Some(table) = tables.get(name) {
                return Ok(Some(table.clone()));
            }
        }

        // Try to create table on-demand
        tracing::debug!("Loading ABAP table on-demand: {}", name);

        #[cfg(feature = "federation")]
        let result = create_federated_table(name.to_string(), self.pool.clone()).await;

        #[cfg(not(feature = "federation"))]
        let result = AbapTableProvider::try_new(name.to_string(), self.pool.clone())
            .await
            .map(|p| Arc::new(p) as Arc<dyn TableProvider>);

        match result {
            Ok(table) => {
                self.tables.write().insert(name.to_string(), table.clone());
                Ok(Some(table))
            }
            Err(e) => {
                tracing::warn!("Failed to load ABAP table {}: {}", name, e);
                Ok(None)
            }
        }
    }

    fn table_exist(&self, name: &str) -> bool {
        self.tables.read().contains_key(name)
    }
}

/// Helper to register an ABAP catalog in a DataFusion session
pub async fn register_abap_catalog(
    ctx: &datafusion::execution::context::SessionContext,
    catalog_name: &str,
    config: crate::connection::AbapConnectionConfig,
) -> Result<()> {
    let catalog = AbapCatalogProvider::try_new(config).await?;
    ctx.register_catalog(catalog_name, Arc::new(catalog));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::AbapConnectionConfig;

    #[tokio::test]
    async fn test_catalog_creation() {
        // This would require a real ODBC connection
        // In practice, mock the connection or use integration tests
    }

    #[test]
    fn test_schema_provider_creation() {
        let config = AbapConnectionConfig::new("DSN=test".to_string());
        let pool = AbapConnectionPool::try_new(config).unwrap();
        let schema = AbapSchemaProvider::new("test_schema".to_string(), pool);

        assert_eq!(schema.name(), "test_schema");
        assert_eq!(schema.table_names().len(), 0);
    }
}
