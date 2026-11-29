//! Physical execution plan for ABAP SQL queries

use crate::connection::AbapConnectionPool;
use crate::error::{AbapError, Result};
use arrow::datatypes::SchemaRef;
use arrow::record_batch::RecordBatch;
use arrow_odbc_abap::OdbcReaderBuilder;
use datafusion::common::tree_node::TreeNodeRecursion;
use datafusion::execution::{RecordBatchStream, SendableRecordBatchStream, TaskContext};
use datafusion::physical_expr::{EquivalenceProperties, Partitioning};
use datafusion::physical_plan::{DisplayAs, DisplayFormatType, ExecutionPlan, PlanProperties};
use datafusion_physical_plan::execution_plan::{Boundedness, EmissionType};
use futures::stream::Stream;
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tokio::sync::mpsc;

/// Physical execution plan for ABAP SQL queries
#[derive(Debug, Clone)]
pub struct AbapExec {
    /// SQL query to execute
    sql: String,
    /// Arrow schema of the result
    schema: SchemaRef,
    /// Connection pool
    pool: AbapConnectionPool,
    /// Plan properties
    properties: Arc<PlanProperties>,
}

impl AbapExec {
    /// Create a new ABAP execution plan
    pub fn new(sql: String, schema: SchemaRef, pool: AbapConnectionPool) -> Self {
        // Create plan properties
        let eq_properties = EquivalenceProperties::new(schema.clone());
        let partitioning = Partitioning::UnknownPartitioning(1);
        let properties = Arc::new(PlanProperties::new(
            eq_properties,
            partitioning,
            EmissionType::Final,
            Boundedness::Bounded,
        ));

        Self {
            sql,
            schema,
            pool,
            properties,
        }
    }

    /// Get the SQL query
    pub fn sql(&self) -> &str {
        &self.sql
    }
}

impl DisplayAs for AbapExec {
    fn fmt_as(&self, t: DisplayFormatType, f: &mut fmt::Formatter) -> fmt::Result {
        match t {
            DisplayFormatType::Default
            | DisplayFormatType::Verbose
            | DisplayFormatType::TreeRender => {
                write!(f, "AbapExec: sql=[{}]", self.sql)
            }
        }
    }
}

impl ExecutionPlan for AbapExec {
    fn name(&self) -> &str {
        "AbapExec"
    }

    fn schema(&self) -> SchemaRef {
        self.schema.clone()
    }

    fn properties(&self) -> &Arc<PlanProperties> {
        &self.properties
    }

    fn children(&self) -> Vec<&Arc<dyn ExecutionPlan>> {
        vec![]
    }

    fn with_new_children(
        self: Arc<Self>,
        children: Vec<Arc<dyn ExecutionPlan>>,
    ) -> datafusion::error::Result<Arc<dyn ExecutionPlan>> {
        if children.is_empty() {
            Ok(self)
        } else {
            Err(datafusion::error::DataFusionError::Internal(
                "AbapExec cannot have children".to_string(),
            ))
        }
    }

    fn apply_expressions(
        &self,
        _f: &mut dyn FnMut(
            &Arc<dyn datafusion::physical_expr::PhysicalExpr>,
        ) -> datafusion::common::Result<TreeNodeRecursion>,
    ) -> datafusion::common::Result<TreeNodeRecursion> {
        // No expressions to apply in ABAP exec
        Ok(TreeNodeRecursion::Continue)
    }

    fn execute(
        &self,
        partition: usize,
        _context: Arc<TaskContext>,
    ) -> datafusion::error::Result<SendableRecordBatchStream> {
        if partition != 0 {
            return Err(datafusion::error::DataFusionError::Internal(format!(
                "AbapExec only supports a single partition, got partition {}",
                partition
            )));
        }

        let stream = AbapStream::new(self.sql.clone(), self.schema.clone(), self.pool.clone());

        Ok(Box::pin(stream))
    }
}

/// Streaming reader for ABAP SQL query results
struct AbapStream {
    /// Receiver for record batches
    receiver: mpsc::Receiver<Result<RecordBatch>>,
    /// Arrow schema
    schema: SchemaRef,
}

impl AbapStream {
    /// Create a new ABAP stream
    fn new(sql: String, schema: SchemaRef, pool: AbapConnectionPool) -> Self {
        let (sender, receiver) = mpsc::channel(4);
        let schema_clone = schema.clone();

        // Spawn a blocking task to execute the query and stream results
        tokio::spawn(async move {
            let result = Self::stream_query(sql, schema_clone, pool, sender).await;
            if let Err(e) = result {
                tracing::error!("ABAP query streaming failed: {}", e);
            }
        });

        Self { receiver, schema }
    }

    /// Stream query results through a channel
    async fn stream_query(
        sql: String,
        schema: SchemaRef,
        pool: AbapConnectionPool,
        sender: mpsc::Sender<Result<RecordBatch>>,
    ) -> Result<()> {
        let batch_size = pool.config().batch_size;

        pool.with_connection(move |conn| {
            tracing::debug!("Executing ABAP SQL: {}", sql);

            // Prepare and execute query
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| AbapError::internal(format!("Failed to prepare ABAP query: {}", e)))?;

            let cursor = stmt
                .execute(())
                .map_err(|e| AbapError::internal(format!("Failed to execute ABAP query: {}", e)))?
                .ok_or_else(|| AbapError::internal("No result set returned"))?;

            // Create ODBC reader with Arrow schema
            let mut reader = OdbcReaderBuilder::new()
                .with_max_bytes_per_batch(batch_size)
                .with_schema(schema)
                .build(cursor)
                .map_err(|e| {
                    AbapError::ArrowOdbc(format!("Failed to create ODBC reader: {}", e))
                })?;

            // Stream batches
            let runtime = tokio::runtime::Handle::current();
            loop {
                match reader.next() {
                    Some(Ok(batch)) => {
                        tracing::trace!(
                            "Read batch with {} rows, {} columns",
                            batch.num_rows(),
                            batch.num_columns()
                        );

                        // Send batch through channel
                        if runtime.block_on(sender.send(Ok(batch))).is_err() {
                            // Receiver dropped, stop streaming
                            break;
                        }
                    }
                    Some(Err(e)) => {
                        let err = AbapError::ArrowOdbc(format!("{}", e));
                        let _ = runtime.block_on(sender.send(Err(err)));
                        break;
                    }
                    None => {
                        // End of stream
                        break;
                    }
                }
            }

            Ok(())
        })
        .await
    }
}

impl Stream for AbapStream {
    type Item = datafusion::error::Result<RecordBatch>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        match self.receiver.poll_recv(cx) {
            Poll::Ready(Some(Ok(batch))) => Poll::Ready(Some(Ok(batch))),
            Poll::Ready(Some(Err(e))) => Poll::Ready(Some(Err(
                datafusion::error::DataFusionError::External(Box::new(e)),
            ))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl RecordBatchStream for AbapStream {
    fn schema(&self) -> SchemaRef {
        self.schema.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abap_exec_creation() {
        use arrow::datatypes::{DataType, Field, Schema};

        let schema = Arc::new(Schema::new(vec![Field::new("id", DataType::Int32, false)]));

        let config = crate::connection::AbapConnectionConfig::new("DSN=test".to_string());
        let pool = AbapConnectionPool::try_new(config).unwrap();

        let exec = AbapExec::new("SELECT * FROM TEST".to_string(), schema.clone(), pool);

        assert_eq!(exec.sql(), "SELECT * FROM TEST");
        assert_eq!(exec.schema().fields().len(), 1);
    }
}
