# Publishing to crates.io

> **Note:** This project has automated releases! See [AUTOMATED_RELEASE.md](AUTOMATED_RELEASE.md) for the recommended approach.

This document describes manual publishing. For automated releases via GitHub Actions, use the automated approach instead.

## Pre-Publication Checklist

### ✅ Completed
- [x] Version set to 0.3.0
- [x] CHANGELOG.md created and up-to-date
- [x] README.md comprehensive and clear
- [x] LICENSE file (Apache-2.0)
- [x] All tests passing (36/36)
- [x] Zero clippy warnings
- [x] Documentation complete
- [x] Examples working (5 examples)
- [x] CI configured and passing
- [x] Repository metadata in Cargo.toml
- [x] Badges added to README

### 📋 Before Publishing

1. **Verify CI is Green**
   ```bash
   # Check: https://github.com/sat-infotech/datafusion-abap-sql/actions
   # Ensure all jobs (Test Suite, Rustfmt, Clippy, Documentation, Build) pass
   ```

2. **Local Verification**
   ```bash
   # Clean build
   cargo clean
   cargo build --release
   
   # Run all tests
   cargo test --all
   
   # Check documentation builds
   cargo doc --no-deps
   
   # Verify examples compile
   cargo build --examples
   
   # Run clippy
   cargo clippy --all-targets -- -D warnings
   
   # Check formatting
   cargo fmt -- --check
   ```

3. **Dry Run**
   ```bash
   cargo publish --dry-run
   ```

## Publishing Steps

### 1. Ensure You Have crates.io Access

```bash
# Login to crates.io (if not already logged in)
cargo login
# This will prompt for your API token from https://crates.io/me
```

### 2. Create Git Tag

```bash
# Create annotated tag
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"

# Push tag to GitHub
git push origin v0.3.0
```

### 3. Publish to crates.io

```bash
# Final verification
cargo publish --dry-run

# If dry-run passes, publish for real
cargo publish

# This will:
# 1. Package the crate
# 2. Upload to crates.io
# 3. Build documentation
# 4. Publish to docs.rs
```

### 4. Create GitHub Release

1. Go to: https://github.com/sat-infotech/datafusion-abap-sql/releases/new
2. Select tag: v0.3.0
3. Release title: `v0.3.0 - Aggregate Pushdown Infrastructure`
4. Description: (Copy from CHANGELOG.md)
5. Click "Publish release"

### 5. Post-Publication Verification

```bash
# Wait 2-3 minutes for crates.io to process

# Verify package is live
curl https://crates.io/api/v1/crates/datafusion-abap-sql | jq .

# Verify documentation is live
# Check: https://docs.rs/datafusion-abap-sql/0.3.0

# Test installation in a new project
mkdir /tmp/test-install
cd /tmp/test-install
cargo init
cargo add datafusion-abap-sql@0.3.0
cargo build
```

## Post-Release Tasks

### 1. Update VERSION for Next Release

```toml
# In Cargo.toml
version = "0.3.1-dev"  # or "0.4.0-dev" for next version
```

### 2. Announce Release

- [ ] Post on GitHub Discussions
- [ ] Tweet/LinkedIn announcement (if applicable)
- [ ] Update any dependent projects
- [ ] Notify SAP community (if applicable)

### 3. Monitor Issues

- Watch for installation issues
- Check docs.rs built correctly
- Monitor GitHub Issues for bugs

## Troubleshooting

### "insufficient permissions" Error

**Problem:** You don't have publish rights to this crate.

**Solution:** 
- If this is the first publish: You're good to go!
- If already published: Request access from current owners
- Alternative: Publish under a different name

### Documentation Build Fails

**Problem:** docs.rs can't build your docs.

**Solution:**
1. Check locally: `cargo doc --no-deps`
2. Ensure all dependencies are from crates.io (no git deps)
3. Add docs.rs metadata if needed:
   ```toml
   [package.metadata.docs.rs]
   all-features = true
   ```

### Package Too Large

**Problem:** Crate exceeds 10MB limit.

**Solution:**
1. Check `.gitignore` excludes target/ and large files
2. Add exclude to Cargo.toml:
   ```toml
   exclude = [
       "target/",
       ".github/",
       "*.md",  # Keep only README.md
   ]
   ```

### ODBC Dependency Issues

**Note:** Users will need to install ODBC libraries on their system.

**Documentation:** Already covered in README.md Prerequisites section:
- Ubuntu/Debian: `apt-get install unixodbc-dev`
- macOS: `brew install unixodbc`
- Windows: Built-in

## Version History

| Version | Date | Notes |
|---------|------|-------|
| 0.3.0 | 2026-11-28 | Initial crates.io release |
| | | - Core ODBC connectivity |
| | | - Filter/projection/join pushdown |
| | | - 70+ scalar functions |
| | | - CASE expressions |
| | | - Aggregate pushdown infrastructure |

## Release Checklist Summary

Before running `cargo publish`:

- [ ] CI is green
- [ ] All tests pass locally
- [ ] Documentation builds
- [ ] Examples compile
- [ ] CHANGELOG.md updated
- [ ] Version bumped in Cargo.toml
- [ ] Git tag created
- [ ] `cargo publish --dry-run` succeeds

After publishing:

- [ ] Verify on crates.io
- [ ] Check docs.rs
- [ ] Create GitHub release
- [ ] Test installation
- [ ] Announce release

## Support

If you encounter issues:
1. Check this document
2. Review crates.io publishing docs: https://doc.rust-lang.org/cargo/reference/publishing.html
3. Open GitHub issue: https://github.com/sat-infotech/datafusion-abap-sql/issues

---

**Ready to publish?** Double-check the CI is green, then run:

```bash
cargo publish
```

🚀 Good luck!
