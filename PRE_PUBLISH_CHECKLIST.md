# Pre-Publication Checklist for v0.3.0

## ✅ Code Quality

- [x] **Build**: Clean build with zero errors
- [x] **Tests**: 36/36 passing
- [x] **Clippy**: Zero warnings
- [x] **Formatting**: Code formatted with `cargo fmt`
- [x] **Documentation**: All public APIs documented
- [x] **Examples**: 5 examples compile and are well-documented

## ✅ Package Metadata

- [x] **Version**: 0.3.0 set in Cargo.toml
- [x] **Description**: Clear and concise
- [x] **Keywords**: Relevant (datafusion, arrow, sap, abap, odbc)
- [x] **Categories**: database
- [x] **License**: Apache-2.0
- [x] **Repository**: GitHub URL set
- [x] **Homepage**: Added
- [x] **Documentation**: docs.rs URL set
- [x] **README**: Comprehensive with badges
- [x] **Rust Version**: 1.75 (MSRV set)

## ✅ Documentation

- [x] **README.md**: Complete with examples and installation guide
- [x] **CHANGELOG.md**: v0.3.0 changes documented
- [x] **LICENSE**: Apache-2.0 file present
- [x] **CONTRIBUTING.md**: Guidelines for contributors
- [x] **STATUS.md**: Current project status
- [x] **PUBLISHING.md**: Release process documented

## ⚠️ CI Status

- [ ] **GitHub Actions**: Check if CI is passing
  - URL: https://github.com/sat-infotech/datafusion-abap-sql/actions
  - Wait for the ODBC fix commit to complete CI run
  - Expected: All jobs green ✅

## ⚠️ Pre-Publication Steps (DO BEFORE `cargo publish`)

### 1. Verify CI is Green
```bash
# Open: https://github.com/sat-infotech/datafusion-abap-sql/actions
# Ensure the latest commit (9f18a9d) has all jobs passing
```

**Status:** ⏳ Waiting for CI to complete

### 2. Create Git Tag
```bash
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"
git push origin v0.3.0
```

**Status:** ⏳ Do after CI passes

### 3. Final Local Verification
```bash
# Clean build
cargo clean
cargo build --release

# All tests
cargo test --all

# Documentation
cargo doc --no-deps

# Dry run
cargo publish --dry-run
```

**Status:** ✅ Dry-run already passed

### 4. Publish to crates.io
```bash
# Login (if needed)
cargo login

# Publish
cargo publish
```

**Status:** ⏳ Ready when you are!

## 📋 Important Notes

### Known Limitations (Documented)
1. **Aggregate pushdown**: Infrastructure exists but not wired up (use CDS views)
2. **HAVING clauses**: Not implemented (use CDS views)
3. **Window functions**: Not pushed down (use CDS views)
4. **Read-only**: By design, no DML operations

### Dependencies
- All dependencies are from crates.io ✅
- No git dependencies ✅
- Latest stable versions ✅
- DataFusion 56.0, Arrow 60.2, arrow-odbc 27.1

### User Requirements (Documented in README)
Users will need:
1. ODBC driver manager (`unixodbc` on Linux/macOS)
2. SAP HANA ODBC driver (from SAP)
3. Access to SAP S/4HANA Cloud or On-Premise

## 🚀 Publication Command

**When ready:**
```bash
# Double-check CI is green first!
# Then:
cargo publish
```

## 📦 What Gets Published

Package includes:
- Source code (src/)
- Examples (examples/)
- Tests (tests/)
- Documentation (README.md, CHANGELOG.md, etc.)
- Cargo.toml and Cargo.lock
- LICENSE

Package excludes (via .gitignore):
- target/
- .git/
- .github/ (CI configs not needed in package)

## ✨ Post-Publication

After `cargo publish` succeeds:

1. **Verify on crates.io** (wait 2-3 minutes)
   - https://crates.io/crates/datafusion-abap-sql

2. **Check docs.rs** (wait 5-10 minutes for build)
   - https://docs.rs/datafusion-abap-sql/0.3.0

3. **Create GitHub Release**
   - https://github.com/sat-infotech/datafusion-abap-sql/releases/new
   - Tag: v0.3.0
   - Copy CHANGELOG.md content

4. **Test Installation**
   ```bash
   cargo init test-project
   cd test-project
   cargo add datafusion-abap-sql
   cargo build
   ```

## 🎯 Ready Status

**Current Status:** 95% Ready

**Blockers:**
- ⏳ Wait for CI to pass (ODBC fix is in, should pass next run)

**Once CI is green:**
- ✅ Create git tag
- ✅ Run `cargo publish`
- ✅ Create GitHub release
- ✅ Announce! 🎉

---

**Questions?**
- Review PUBLISHING.md for detailed steps
- Check STATUS.md for project status
- See WHAT_YOU_WERE_MISSING.md for known gaps
