//! ODBC connection management for ABAP SQL Services

use crate::error::{AbapError, Result};
use odbc_api::{ConnectionOptions, Environment};
use parking_lot::Mutex;
use std::sync::Arc;

/// Configuration for connecting to SAP ABAP SQL Services via ODBC
#[derive(Debug, Clone)]
pub struct AbapConnectionConfig {
    /// ODBC connection string
    /// Example: "Driver={HDBODBC};Host=api.example.com;Port=443;TypeMap=semantic;Client=100;User=USER;Pwd=PASSWORD;ServicePath=/sap/bc/sql/sql1/sap/ZI_VIEW"
    pub connection_string: String,

    /// Maximum batch size for fetching records (default: 65536)
    pub batch_size: usize,

    /// Query timeout in seconds (None = no timeout)
    pub query_timeout_secs: Option<u32>,

    /// Connection timeout in seconds (default: 30)
    pub connection_timeout_secs: u32,
}

impl AbapConnectionConfig {
    /// Create a new connection configuration
    pub fn new(connection_string: String) -> Self {
        Self {
            connection_string,
            batch_size: 65536,
            query_timeout_secs: None,
            connection_timeout_secs: 30,
        }
    }

    /// Set the batch size for fetching records
    pub fn with_batch_size(mut self, batch_size: usize) -> Self {
        self.batch_size = batch_size;
        self
    }

    /// Set the query timeout
    pub fn with_query_timeout(mut self, timeout_secs: u32) -> Self {
        self.query_timeout_secs = Some(timeout_secs);
        self
    }

    /// Set the connection timeout
    pub fn with_connection_timeout(mut self, timeout_secs: u32) -> Self {
        self.connection_timeout_secs = timeout_secs;
        self
    }
}

/// Thread-safe ODBC connection pool for ABAP SQL Services
///
/// This pool manages ODBC connections safely across async tasks by:
/// - Using a single ODBC Environment (which must be created once per process)
/// - Creating connections on-demand in blocking contexts
/// - Leveraging `spawn_blocking` to avoid blocking Tokio worker threads
#[derive(Clone)]
pub struct AbapConnectionPool {
    config: Arc<AbapConnectionConfig>,
    environment: Arc<Mutex<Environment>>,
}

impl AbapConnectionPool {
    /// Create a new connection pool
    pub fn try_new(config: AbapConnectionConfig) -> Result<Self> {
        let environment = Environment::new()
            .map_err(|e| AbapError::config(format!("Failed to create ODBC environment: {}", e)))?;

        Ok(Self {
            config: Arc::new(config),
            environment: Arc::new(Mutex::new(environment)),
        })
    }

    /// Get the connection configuration
    pub fn config(&self) -> &AbapConnectionConfig {
        &self.config
    }

    /// Execute a function with a new ODBC connection in a blocking context
    ///
    /// This method:
    /// 1. Acquires a lock on the ODBC environment
    /// 2. Creates a new connection
    /// 3. Executes the provided function
    /// 4. Automatically closes the connection when done
    pub async fn with_connection<F, T>(&self, f: F) -> Result<T>
    where
        F: FnOnce(odbc_api::Connection<'_>) -> Result<T> + Send + 'static,
        T: Send + 'static,
    {
        let config = self.config.clone();
        let environment = self.environment.clone();

        tokio::task::spawn_blocking(move || {
            let env = environment.lock();

            // Create connection with timeout
            let connection = env
                .connect_with_connection_string(
                    &config.connection_string,
                    ConnectionOptions {
                        login_timeout_seconds: Some(config.connection_timeout_secs),
                        ..Default::default()
                    },
                )
                .map_err(|e| {
                    AbapError::config(format!("Failed to connect to ABAP SQL service: {}", e))
                })?;

            // Set query timeout if configured
            if let Some(timeout) = config.query_timeout_secs {
                connection.set_query_timeout(timeout).map_err(|e| {
                    AbapError::config(format!("Failed to set query timeout: {}", e))
                })?;
            }

            f(connection)
        })
        .await
        .map_err(|e| AbapError::internal(format!("Task join error: {}", e)))?
    }

    /// Test the connection by executing a simple query
    pub async fn test_connection(&self) -> Result<()> {
        self.with_connection(|conn| {
            let mut stmt = conn
                .prepare("SELECT 1 FROM DUMMY")
                .map_err(|e| AbapError::config(format!("Test query failed: {}", e)))?;

            stmt.execute()
                .map_err(|e| AbapError::config(format!("Test query execution failed: {}", e)))?;

            Ok(())
        })
        .await
    }
}

impl std::fmt::Debug for AbapConnectionPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AbapConnectionPool")
            .field("config", &self.config)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_builder() {
        let config = AbapConnectionConfig::new("DSN=test".to_string())
            .with_batch_size(10000)
            .with_query_timeout(60)
            .with_connection_timeout(15);

        assert_eq!(config.batch_size, 10000);
        assert_eq!(config.query_timeout_secs, Some(60));
        assert_eq!(config.connection_timeout_secs, 15);
    }
}
