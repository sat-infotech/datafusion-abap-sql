# Contributing to DataFusion ABAP SQL

Thank you for your interest in contributing! This document provides guidelines and instructions for contributing.

## Table of Contents

1. [Code of Conduct](#code-of-conduct)
2. [Getting Started](#getting-started)
3. [Development Setup](#development-setup)
4. [Project Structure](#project-structure)
5. [Making Changes](#making-changes)
6. [Testing](#testing)
7. [Submitting Changes](#submitting-changes)
8. [Coding Standards](#coding-standards)

## Code of Conduct

This project adheres to a code of conduct that promotes a welcoming and inclusive environment. Please be respectful and professional in all interactions.

## Getting Started

### Prerequisites

- Rust 1.70 or later
- SAP HANA ODBC driver (for integration tests)
- Git

### Fork and Clone

1. Fork the repository on GitHub
2. Clone your fork locally:
   ```bash
   git clone https://github.com/YOUR_USERNAME/datafusion-abap-sql.git
   cd datafusion-abap-sql
   ```
3. Add upstream remote:
   ```bash
   git remote add upstream https://github.com/ORIGINAL_OWNER/datafusion-abap-sql.git
   ```

## Development Setup

### Install Dependencies

```bash
# Install Rust toolchain
rustup update stable

# Install development tools
rustup component add rustfmt clippy
```

### Build the Project

```bash
cargo build
```

### Run Tests

```bash
# Run unit tests
cargo test --lib

# Run integration tests (requires ODBC connection)
export ABAP_ODBC_CONNECTION_STRING="Driver={HDBODBC};..."
cargo test --test integration_tests -- --ignored
```

### Check Code Quality

```bash
# Format code
cargo fmt

# Run linter
cargo clippy -- -D warnings

# Generate documentation
cargo doc --open
```

## Project Structure

```
datafusion-abap-sql/
├── src/
│   ├── lib.rs           # Library entry point
│   ├── connection.rs    # ODBC connection management
│   ├── schema.rs        # Schema discovery and type mapping
│   ├── sql.rs           # SQL generation and expression translation
│   ├── table.rs         # TableProvider implementation
│   ├── exec.rs          # Physical execution plan
│   ├── federation.rs    # Federation support
│   ├── catalog.rs       # Catalog and schema providers
│   └── error.rs         # Error types
├── examples/
│   ├── abap_only_query.rs      # ABAP-only query example
│   └── federated_query.rs      # Federated query example
├── tests/
│   └── integration_tests.rs    # Integration tests
├── Cargo.toml
├── README.md
├── GETTING_STARTED.md
└── CONTRIBUTING.md
```

## Making Changes

### Branch Naming

Use descriptive branch names:
- `feature/add-aggregation-pushdown`
- `fix/null-handling-bug`
- `docs/improve-readme`
- `refactor/simplify-sql-generation`

### Commit Messages

Follow conventional commit format:

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types:**
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation changes
- `refactor`: Code refactoring
- `test`: Test changes
- `chore`: Build/tooling changes
- `perf`: Performance improvements

**Examples:**
```
feat(federation): add support for aggregation pushdown

Implement logic to push COUNT, SUM, AVG, MIN, MAX aggregations
to SAP HANA when possible. This significantly improves query
performance for aggregation queries.

Closes #123
```

```
fix(schema): handle NULL values in DATS fields

Previously, NULL DATS fields caused parsing errors. Now they
are correctly represented as NULL Date32 values.

Fixes #456
```

## Testing

### Unit Tests

Write unit tests for all new functionality:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_feature() {
        // Arrange
        let input = "test";
        
        // Act
        let result = my_function(input);
        
        // Assert
        assert_eq!(result, expected);
    }
}
```

### Integration Tests

Add integration tests for end-to-end scenarios:

```rust
#[tokio::test]
#[ignore]  // Requires ODBC connection
async fn test_new_query_pattern() {
    let connection_string = get_test_connection_string()
        .expect("ABAP_ODBC_CONNECTION_STRING not set");
    
    // Test implementation
}
```

### Test Coverage

Aim for high test coverage:
- Core logic: 80%+ coverage
- Error paths: Include failure tests
- Edge cases: Test boundary conditions

## Submitting Changes

### Pre-submission Checklist

Before submitting a PR, ensure:

- [ ] Code compiles without warnings: `cargo build`
- [ ] All tests pass: `cargo test`
- [ ] Code is formatted: `cargo fmt`
- [ ] No clippy warnings: `cargo clippy -- -D warnings`
- [ ] Documentation is updated
- [ ] Examples work (if applicable)
- [ ] CHANGELOG.md is updated (for significant changes)

### Pull Request Process

1. **Update your fork:**
   ```bash
   git fetch upstream
   git rebase upstream/main
   ```

2. **Push your branch:**
   ```bash
   git push origin feature/your-feature
   ```

3. **Create Pull Request:**
   - Go to GitHub and create a PR from your branch
   - Fill out the PR template
   - Link any related issues

4. **Code Review:**
   - Address reviewer feedback
   - Push updates to your branch
   - Request re-review when ready

5. **Merge:**
   - Maintainers will merge when approved
   - Delete your branch after merge

### PR Title Format

Follow conventional commit format:
```
feat: add support for BLOB columns
fix: resolve connection pool deadlock
docs: improve federation examples
```

### PR Description Template

```markdown
## Description
Brief description of changes

## Motivation
Why are these changes needed?

## Changes
- Bullet list of changes
- Include breaking changes if any

## Testing
How have you tested these changes?

## Checklist
- [ ] Tests added/updated
- [ ] Documentation updated
- [ ] Examples updated (if applicable)
- [ ] No breaking changes (or documented)
```

## Coding Standards

### Rust Style

Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/):

1. **Naming:**
   - Types: `PascalCase`
   - Functions/methods: `snake_case`
   - Constants: `SCREAMING_SNAKE_CASE`

2. **Documentation:**
   ```rust
   /// Brief description
   ///
   /// Longer description with details.
   ///
   /// # Arguments
   ///
   /// * `param` - Description of parameter
   ///
   /// # Returns
   ///
   /// Description of return value
   ///
   /// # Errors
   ///
   /// When this function returns errors
   ///
   /// # Examples
   ///
   /// ```
   /// let result = function(param);
   /// ```
   pub fn function(param: Type) -> Result<ReturnType> {
       // Implementation
   }
   ```

3. **Error Handling:**
   - Use `Result` for recoverable errors
   - Use descriptive error messages
   - Include context in errors

4. **Async Code:**
   - Prefer `async fn` over manual `Future` impl
   - Use `spawn_blocking` for blocking operations
   - Document blocking behavior

### Code Organization

1. **Module Structure:**
   - One module per file
   - Public API in `lib.rs`
   - Private helpers in separate modules

2. **Imports:**
   ```rust
   // Standard library
   use std::sync::Arc;
   
   // External crates
   use datafusion::prelude::*;
   
   // Internal crate
   use crate::error::Result;
   ```

3. **Visibility:**
   - Only expose what's necessary
   - Use `pub(crate)` for internal APIs
   - Document public APIs thoroughly

### Performance Guidelines

1. **Avoid Allocations:**
   - Use `&str` instead of `String` where possible
   - Reuse buffers when feasible
   - Use `Cow` for conditional ownership

2. **Async Best Practices:**
   - Don't block async runtime
   - Use `spawn_blocking` for CPU-intensive work
   - Minimize lock contention

3. **Memory Efficiency:**
   - Stream large datasets
   - Use appropriate batch sizes
   - Release resources promptly

## Documentation

### Code Documentation

- Document all public APIs
- Include examples where helpful
- Explain non-obvious behavior
- Document panics and errors

### README Updates

Update README for:
- New features
- API changes
- Configuration options
- Examples

### Changelog

Add entries to CHANGELOG.md for:
- New features
- Bug fixes
- Breaking changes
- Deprecations

Format:
```markdown
## [Unreleased]

### Added
- New feature description (#PR)

### Changed
- Change description (#PR)

### Fixed
- Bug fix description (#PR)
```

## Getting Help

- **Questions:** Open a discussion on GitHub
- **Bugs:** File an issue with details
- **Ideas:** Share in GitHub discussions
- **Chat:** Join our community chat (if available)

## License

By contributing, you agree that your contributions will be licensed under the Apache License 2.0.

## Recognition

Contributors will be recognized in:
- README.md contributors section
- Release notes
- Project documentation

Thank you for contributing! 🎉
