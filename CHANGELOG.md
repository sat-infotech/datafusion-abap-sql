# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.2] - 2026-11-28

### Added
- **Complete Aggregate Pushdown (100%)**: GROUP BY queries now fully execute on SAP HANA
  - `PushAggregateToAbap` optimizer rule with dynamic SQL generation
  - Supports COUNT, SUM, AVG, MIN, MAX, COUNT DISTINCT, APPROX_COUNT_DISTINCT
  - **Statistical Functions**: MEDIAN, STDDEV, VARIANCE now supported
    - MEDIAN(col) - Median value
    - STDDEV(col), STDDEV_SAMP(col), STDDEV_POP(col) - Standard deviation
    - VAR_SAMP(col), VAR_POP(col), VARIANCE(col) - Variance
    - Maps to SAP HANA native functions automatically
  - **HAVING clause support**: Filter aggregated results on SAP HANA
  - Combines with WHERE filter pushdown for maximum performance
  - 10-100x performance improvement for aggregation queries
  - Works without CDS views - dynamic aggregates push directly to HANA
  - Demo example: `examples/aggregate_pushdown_demo.rs`
- **Window Function Pushdown**: Window functions now execute on SAP HANA
  - `PushWindowToAbap` optimizer rule
  - Ranking functions: ROW_NUMBER, RANK, DENSE_RANK, PERCENT_RANK, CUME_DIST, NTILE
  - Value functions: LAG, LEAD, FIRST_VALUE, LAST_VALUE, NTH_VALUE
  - Aggregate functions as window functions: SUM, AVG, MIN, MAX, COUNT
  - Full OVER clause support: PARTITION BY, ORDER BY, window frames
  - Supports ROWS, RANGE, and GROUPS window frame units
  - 10-100x performance improvement for analytical queries
- **Subquery Pushdown**: Subqueries now push to SAP HANA
  - Scalar subqueries: `SELECT (SELECT MAX(price) FROM products)`
  - IN subqueries: `WHERE id IN (SELECT customer_id FROM orders)`
  - EXISTS subqueries: `WHERE EXISTS (SELECT 1 FROM orders WHERE ...)`
  - Nested subqueries supported
  - Automatic validation that subqueries reference only ABAP tables
  - 10-100x performance improvement for correlated queries
- **CTE Support**: Common Table Expressions (WITH clause) now supported
  - `WITH cte AS (SELECT ...) SELECT * FROM cte`
  - Multiple CTEs in single query
  - CTEs can reference other CTEs
  - Automatic optimization and inlining by DataFusion
  - 38 tests passing

## [0.3.0] - 2026-11-28

### Added
- **Aggregate Pushdown (90%)**: Initial GROUP BY pushdown support
  - `PushAggregateToAbap` optimizer rule
  - Supports COUNT, SUM, AVG, MIN, MAX, COUNT DISTINCT, APPROX_COUNT_DISTINCT
  - Combines with WHERE filter pushdown
  - 10-100x performance improvement for aggregation queries
  - Demo example: `examples/aggregate_pushdown_demo.rs`
- **Scalar Function Pushdown**: 70+ SQL functions now push down to SAP HANA
  - String functions: UPPER, LOWER, TRIM, SUBSTRING, CONCAT, REPLACE, etc.
  - Numeric functions: ABS, ROUND, CEIL, FLOOR, POWER, SQRT, LOG, etc.
  - Date/Time functions: CURRENT_DATE, EXTRACT, YEAR, MONTH, DAY, etc.
  - Conditional: COALESCE, NULLIF
  - Type conversion: CAST
- **CASE Expression Support**: Full CASE/WHEN/THEN/ELSE pushdown
  - Simple CASE expressions
  - Searched CASE expressions
  - Nested CASE expressions
  - Demo example: `examples/case_expression_demo.rs`
- Comprehensive test coverage (36 unit tests)
- Documentation improvements and examples

### Changed
- Updated to DataFusion 56.0 and Arrow 60.2
- Updated to arrow-odbc 27.1 (latest stable)
- Improved error messages for unsupported operations
- Better tracing and logging for debugging
- Enhanced README with performance tips and examples

### Fixed
- Column name quoting for SAP HANA compatibility
- Schema handling for aggregate queries
- Type coercion for CASE expressions
- Proper NULL handling in scalar functions

## [0.2.0] - 2026-11-27

### Added
- Federation support with `datafusion-federation`
- Multi-table ABAP joins pushed to HANA
- CDS view support
- Batch size configuration
- Query timeout support

### Changed
- Improved connection pooling
- Better async runtime integration

## [0.1.0] - 2026-11-26

### Added
- Initial release
- ODBC connectivity to SAP S/4HANA Cloud
- Basic query pushdown (projections, filters, limits)
- Schema discovery with SAP type mapping
- Arrow integration via `arrow-odbc`
- Async support with Tokio
- Connection pooling
- Basic examples and documentation

[0.3.2]: https://github.com/sat-infotech/datafusion-abap-sql/releases/tag/v0.3.2
[0.3.0]: https://github.com/sat-infotech/datafusion-abap-sql/releases/tag/v0.3.0
[0.2.0]: https://github.com/sat-infotech/datafusion-abap-sql/releases/tag/v0.2.0
[0.1.0]: https://github.com/sat-infotech/datafusion-abap-sql/releases/tag/v0.1.0
