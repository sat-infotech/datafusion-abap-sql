# Publishing to crates.io - Complete Guide

## 🎯 Overview

This project is configured for **automated publishing** to crates.io via GitHub Actions. When you create a GitHub Release, the package is automatically published to crates.io.

## ✨ Quick Start

### One-Time Setup (5 minutes)

#### 1. Get crates.io API Token

```bash
# Visit: https://crates.io/settings/tokens
# Click "New Token"
# Name: github-actions-datafusion-abap-sql
# Copy the token (shown only once!)
```

#### 2. Add Secret to GitHub

```bash
# Visit: https://github.com/sat-infotech/datafusion-abap-sql/settings/secrets/actions
# Click "New repository secret"
# Name: CARGO_REGISTRY_TOKEN
# Value: (paste your crates.io token)
# Click "Add secret"
```

✅ **Setup complete!**

### Publishing a Release (2 minutes)

#### Step 1: Prepare
```bash
# Ensure version is correct in Cargo.toml
# Update CHANGELOG.md
# Ensure CI is passing
git status  # Should be clean
```

#### Step 2: Create Tag
```bash
git tag -a v0.3.0 -m "Release v0.3.0"
git push origin v0.3.0
```

#### Step 3: Create GitHub Release
```bash
# Go to: https://github.com/sat-infotech/datafusion-abap-sql/releases/new
# Select tag: v0.3.0
# Title: v0.3.0 - Aggregate Pushdown Infrastructure
# Description: (copy from CHANGELOG.md)
# Click "Publish release"
```

#### Step 4: Automation! 🎉
The GitHub Action automatically:
- ✅ Verifies version matches tag
- ✅ Runs tests
- ✅ Publishes to crates.io
- ✅ Verifies publication
- ✅ Posts success comment

**Check progress:** https://github.com/sat-infotech/datafusion-abap-sql/actions

## 📚 Documentation

| Document | Purpose |
|----------|---------|
| [RELEASE_SETUP.md](RELEASE_SETUP.md) | ⚡ Quick setup (start here!) |
| [AUTOMATED_RELEASE.md](AUTOMATED_RELEASE.md) | 📖 Detailed automation guide |
| [PUBLISHING.md](PUBLISHING.md) | 🛠️ Manual publishing (backup) |
| [PRE_PUBLISH_CHECKLIST.md](PRE_PUBLISH_CHECKLIST.md) | ✅ Pre-flight checklist |

## 🔍 What You Need

### Before First Release

- [ ] crates.io account (GitHub login works)
- [ ] API token from crates.io
- [ ] `CARGO_REGISTRY_TOKEN` secret in GitHub
- [ ] Clean CI on main branch

### For Each Release

- [ ] Version updated in `Cargo.toml`
- [ ] `CHANGELOG.md` updated
- [ ] CI passing
- [ ] Git tag created
- [ ] GitHub Release published

## 🚀 Release Workflow

```mermaid
graph TD
    A[Update Version] --> B[Update CHANGELOG]
    B --> C[Commit & Push]
    C --> D[Create Git Tag]
    D --> E[Push Tag]
    E --> F[Create GitHub Release]
    F --> G[Automation Starts]
    G --> H{Tests Pass?}
    H -->|Yes| I[Publish to crates.io]
    H -->|No| J[Workflow Fails]
    I --> K[Verify Publication]
    K --> L[Post Comment]
    L --> M[Complete! 🎉]
    J --> N[Fix & Retry]
```

## ✅ Verification

After release, verify:

1. **crates.io** (2-3 minutes)
   ```bash
   curl https://crates.io/api/v1/crates/datafusion-abap-sql | jq .crate.newest_version
   ```

2. **docs.rs** (5-10 minutes)
   - Visit: https://docs.rs/datafusion-abap-sql/0.3.0

3. **Installation test**
   ```bash
   cargo init test-project
   cd test-project
   cargo add datafusion-abap-sql@0.3.0
   cargo build
   ```

## 🆘 Troubleshooting

### Common Issues

| Problem | Solution |
|---------|----------|
| "Secret not found" | Check `CARGO_REGISTRY_TOKEN` exists and is spelled correctly |
| "Invalid token" | Generate new token on crates.io, update GitHub secret |
| "Version mismatch" | Ensure git tag matches Cargo.toml version |
| "Already published" | Cannot republish same version, bump to 0.3.1 |
| "Tests failed" | Fix tests locally, push, delete & recreate release |

### Manual Fallback

If automation fails:
```bash
cargo login  # Enter your token
cargo publish
```

## 🎊 Success Indicators

You'll know it worked when:
- ✅ GitHub workflow shows green checkmark
- ✅ Package appears on https://crates.io/crates/datafusion-abap-sql
- ✅ Documentation builds on https://docs.rs/datafusion-abap-sql
- ✅ Automated comment posted to your GitHub Release
- ✅ Users can `cargo add datafusion-abap-sql`

## 📊 Current Status

**Version:** 0.3.0 (ready to publish)
**CI Status:** ⏳ Waiting for CI to pass
**Setup Status:** ⏳ Need to add `CARGO_REGISTRY_TOKEN`

**Next Steps:**
1. Wait for CI to pass (ODBC fix is in)
2. Add crates.io token to GitHub secrets
3. Create release (automation does the rest!)

## 🎯 Benefits of Automated Releases

✅ **Consistency** - Same process every time
✅ **Quality** - Tests run before publish
✅ **Safety** - Version verification prevents mistakes
✅ **Speed** - 2-3 minutes per release
✅ **Documentation** - Automated comment with links
✅ **Verification** - Confirms package is live

## 📖 Examples

### Successful Release

```
Release v0.3.0 published successfully! 🎉

Package: https://crates.io/crates/datafusion-abap-sql
Documentation: https://docs.rs/datafusion-abap-sql/0.3.0

Users can now install with:
cargo add datafusion-abap-sql@0.3.0

Documentation will be available on docs.rs in 5-10 minutes.
```

### Failed Release (Version Mismatch)

```
❌ Error: Version mismatch!
Git tag is v0.3.0 but Cargo.toml has 0.2.0

Fix: Update Cargo.toml version to 0.3.0
```

## 🔗 Useful Links

- **This Repository:** https://github.com/sat-infotech/datafusion-abap-sql
- **GitHub Actions:** https://github.com/sat-infotech/datafusion-abap-sql/actions
- **crates.io Package:** https://crates.io/crates/datafusion-abap-sql (after first release)
- **Documentation:** https://docs.rs/datafusion-abap-sql (after first release)
- **crates.io Settings:** https://crates.io/settings/tokens

## 💡 Tips

1. **Tag naming:** Always use `v` prefix (e.g., `v0.3.0`)
2. **Cargo.toml version:** No `v` prefix (e.g., `0.3.0`)
3. **Test locally:** Run `cargo publish --dry-run` before releasing
4. **Keep CHANGELOG:** Users appreciate release notes
5. **Semantic versioning:** Follow MAJOR.MINOR.PATCH pattern

## 🎓 Learning Resources

- [crates.io Publishing Guide](https://doc.rust-lang.org/cargo/reference/publishing.html)
- [GitHub Actions Documentation](https://docs.github.com/en/actions)
- [Semantic Versioning](https://semver.org/)

---

**Ready to publish?**

1. ✅ Read [RELEASE_SETUP.md](RELEASE_SETUP.md) for detailed setup
2. ✅ Create crates.io token and add to GitHub secrets
3. ✅ Create GitHub Release when ready
4. ✅ Watch automation do the work! 🚀

**Questions?** Check the documentation or open an issue!
