# Contributing Guide

Thank you for contributing to DataFusion ABAP SQL! This guide will help you get started.

---

## Quick Start

### Prerequisites

- Rust 1.70 or later
- SAP HANA ODBC driver (for integration tests)
- Git

### Setup

```bash
# Fork and clone
git clone https://github.com/YOUR_USERNAME/datafusion-abap-sql.git
cd datafusion-abap-sql

# Add upstream
git remote add upstream https://github.com/sat-infotech/datafusion-abap-sql.git

# Install tools
rustup component add rustfmt clippy

# Build
cargo build

# Test
cargo test
```

---

## Development Workflow

### 1. Create a Branch

```bash
git checkout -b feature/your-feature-name
```

### 2. Make Changes

Edit code, following our [coding standards](#coding-standards).

### 3. Test Your Changes

```bash
# Format code
cargo fmt

# Check for errors
cargo clippy -- -D warnings

# Run tests
cargo test

# Run integration tests (if ODBC available)
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo test --test integration_tests -- --ignored

# Build documentation
cargo doc --no-deps --open
```

### 4. Commit Changes

```bash
git add -A
git commit -m "feat: add awesome feature"
```

**Commit Message Format:**
```
<type>: <description>

[optional body]

[optional footer]
```

**Types:**
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation changes
- `test`: Test changes
- `refactor`: Code refactoring
- `perf`: Performance improvements
- `chore`: Maintenance tasks

### 5. Push and Create PR

```bash
git push origin feature/your-feature-name
```

Then create a Pull Request on GitHub.

---

## Project Structure

```
datafusion-abap-sql/
├── src/
│   ├── lib.rs              # Library entry point, public API
│   ├── connection.rs       # ODBC connection management
│   ├── schema.rs           # Schema discovery, type mapping
│   ├── sql.rs              # SQL generation, expression translation
│   ├── table.rs            # TableProvider implementation
│   ├── exec.rs             # Physical execution plan
│   ├── federation.rs       # Federation optimizer rules
│   ├── catalog.rs          # Catalog and schema providers
│   ├── aggregate.rs        # Aggregate pushdown optimizer
│   ├── window.rs           # Window function pushdown
│   └── error.rs            # Error types
├── examples/               # Usage examples
├── tests/                  # Integration tests
├── benches/                # Benchmarks
└── docs/                   # Additional documentation
```

### Key Components

#### `connection.rs`
- ODBC connection pooling
- Connection string parsing
- Retry logic

#### `schema.rs`
- Arrow schema inference from ODBC
- SAP type mapping (DATS, TIMS, CURR, etc.)
- Column metadata handling

#### `sql.rs`
- Expression translation (DataFusion → SQL)
- Filter pushdown SQL generation
- Aggregate function mapping
- Window function SQL generation

#### `table.rs`
- `TableProvider` trait implementation
- Scan planning and optimization
- Pushed SQL execution

#### `exec.rs`
- `ExecutionPlan` trait implementation
- Arrow batch streaming
- ODBC result set handling

#### `federation.rs`
- Optimizer rules for join pushdown
- Multi-table ABAP query detection
- Federation planning

---

## Adding Features

### Adding a New Scalar Function

1. **Update `expr_to_sql()` in `src/sql.rs`:**

```rust
match func.name() {
    "YOUR_FUNCTION" => {
        // Validate argument count
        if args.len() != expected_count {
            return Err(AbapError::sql_generation(...));
        }
        
        // Convert arguments
        let arg_sql = args.iter()
            .map(|arg| expr_to_sql(arg))
            .collect::<Result<Vec<_>>>()?
            .join(", ");
        
        // Generate SQL (map to HANA function name if different)
        Ok(format!("HANA_FUNCTION_NAME({})", arg_sql))
    }
    // ... existing cases
}
```

2. **Add test in `tests/unit_tests.rs`:**

```rust
#[test]
fn test_your_function_pushdown() {
    let expr = col("column").your_function();
    let sql = expr_to_sql(&expr).unwrap();
    assert_eq!(sql, "HANA_FUNCTION_NAME(column)");
}
```

3. **Update documentation in `FEATURES.md`**

### Adding a New Aggregate Function

1. **Update `aggregate_to_sql()` in `src/sql.rs`:**

```rust
match func_name.as_str() {
    "YOUR_AGGREGATE" => {
        // Validate args
        if args.len() != 1 {
            return Err(AbapError::sql_generation(...));
        }
        
        let arg_sql = expr_to_sql(&args[0])?;
        
        // Map to HANA name if different
        let hana_func = "HANA_AGG_NAME";
        
        if distinct {
            Ok(format!("{}(DISTINCT {})", hana_func, arg_sql))
        } else {
            Ok(format!("{}({})", hana_func, arg_sql))
        }
    }
    // ... existing cases
}
```

2. **Test aggregate pushdown**
3. **Update `FEATURES.md` documentation**

### Adding a New Optimizer Rule

1. **Create new module in `src/`:**

```rust
use datafusion::optimizer::optimizer::OptimizerRule;

pub struct YourOptimizer {
    // fields
}

impl OptimizerRule for YourOptimizer {
    fn name(&self) -> &str {
        "your_optimizer"
    }
    
    fn try_optimize(
        &self,
        plan: &LogicalPlan,
        config: &dyn OptimizerConfig,
    ) -> Result<Option<LogicalPlan>> {
        // Implementation
    }
}
```

2. **Export from `lib.rs`:**

```rust
pub use your_module::YourOptimizer;
```

3. **Document usage in `GETTING_STARTED.md`**

---

## Testing Guidelines

### Unit Tests

Place unit tests in the same file as the code:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_something() {
        // Test code
    }
}
```

### Integration Tests

Place in `tests/` directory:

```rust
#[cfg(test)]
#[ignore] // Requires ODBC connection
mod integration_tests {
    use datafusion_abap_sql::*;
    
    #[tokio::test]
    async fn test_query() {
        // Setup connection
        let config = AbapConnectionConfig::from_env().unwrap();
        
        // Run test
        // ...
    }
}
```

### Test Coverage

Aim for:
- 80%+ code coverage for new features
- 100% coverage for critical paths (SQL generation, type mapping)
- Integration tests for end-to-end scenarios

---

## Coding Standards

### Rust Style

Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/):

```rust
// Good: Clear, idiomatic Rust
pub fn create_connection(config: &ConnectionConfig) -> Result<Connection> {
    Connection::try_new(config)
}

// Bad: Unclear, non-idiomatic
pub fn makeConn(c: &Config) -> Option<Conn> {
    Some(Conn::new(c))
}
```

### Error Handling

Use the `Result` type with custom error types:

```rust
// Good: Descriptive error
return Err(AbapError::sql_generation(
    format!("Unsupported function: {}", func_name)
));

// Bad: Generic error
return Err(anyhow!("Error"));
```

### Documentation

Document all public APIs:

```rust
/// Creates a new ABAP connection with the given configuration.
///
/// # Arguments
///
/// * `config` - Connection configuration including ODBC string
///
/// # Returns
///
/// Returns a `Connection` instance on success.
///
/// # Errors
///
/// Returns `AbapError::Connection` if the connection fails.
///
/// # Example
///
/// ```rust
/// let config = AbapConnectionConfig::new(connection_string);
/// let conn = create_connection(&config)?;
/// ```
pub fn create_connection(config: &ConnectionConfig) -> Result<Connection> {
    // Implementation
}
```

### Performance

- Use `&str` instead of `String` where possible
- Avoid unnecessary allocations
- Use `Arc` for shared immutable data
- Profile before optimizing

```rust
// Good: Efficient
pub fn process(&self, data: &[u8]) -> Result<Vec<u8>> {
    // Process in-place where possible
}

// Bad: Unnecessary clones
pub fn process(&self, data: Vec<u8>) -> Result<Vec<u8>> {
    let copy = data.clone();
    // ...
}
```

---

## Code Review Process

### For Contributors

1. Ensure all tests pass
2. Run `cargo fmt` and `cargo clippy`
3. Write clear commit messages
4. Update documentation
5. Keep PRs focused and reasonably sized

### For Reviewers

1. Check code quality and style
2. Verify test coverage
3. Test locally if possible
4. Provide constructive feedback
5. Approve when ready

---

## Release Process

### Version Numbering

We follow [Semantic Versioning](https://semver.org/):

- **Major (x.0.0)**: Breaking changes
- **Minor (0.x.0)**: New features, backwards compatible
- **Patch (0.0.x)**: Bug fixes, backwards compatible

### Creating a Release

1. **Update version in `Cargo.toml`**
2. **Update `CHANGELOG.md`**
3. **Create git tag:**
   ```bash
   git tag -a v0.3.3 -m "Release v0.3.3"
   git push origin v0.3.3
   ```
4. **GitHub Actions will:**
   - Run tests
   - Build release artifacts
   - Publish to crates.io
   - Create GitHub release

---

## Getting Help

- **Questions:** Open a GitHub Discussion
- **Bugs:** Open a GitHub Issue
- **Security:** Email security@your-domain.com
- **Features:** Open a GitHub Issue with `enhancement` label

---

## License

By contributing, you agree that your contributions will be licensed under the Apache License 2.0.

---

## Recognition

Contributors will be recognized in:
- `CONTRIBUTORS.md` file
- GitHub release notes
- Project documentation

Thank you for making DataFusion ABAP SQL better! 🚀
