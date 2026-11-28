# Complete Automated Release Workflow

## 🎯 Overview

This project has a **fully automated release pipeline**. Push a git tag, and everything happens automatically!

## ⚡ The Super Simple Way

### One-Time Setup (5 minutes)

1. **Add crates.io token to GitHub**
   - Get token: https://crates.io/settings/tokens
   - Add secret: https://github.com/sat-infotech/datafusion-abap-sql/settings/secrets/actions
   - Name: `CARGO_REGISTRY_TOKEN`

### Every Release (1 minute!)

```bash
# 1. Update version in Cargo.toml
# 2. Update CHANGELOG.md
# 3. Commit changes
git add -A
git commit -m "chore: bump version to 0.3.0"
git push origin main

# 4. Create and push tag
git tag -a v0.3.0 -m "Release v0.3.0"
git push origin v0.3.0

# 🎉 THAT'S IT! Automation takes over!
```

## 🔄 What Happens Automatically

### Step 1: CI Runs (2-3 minutes)
**Trigger:** Tag push (e.g., `v0.3.0`)

**Workflow:** `.github/workflows/ci.yml`

**Actions:**
- ✅ Install ODBC dependencies
- ✅ Run all tests (36 tests)
- ✅ Run clippy checks
- ✅ Build documentation
- ✅ Build on Ubuntu, Windows, macOS

**Result:** Ensures code quality before release

### Step 2: GitHub Release Created (30 seconds)
**Trigger:** Tag push (e.g., `v0.3.0`)

**Workflow:** `.github/workflows/tag-release.yml`

**Actions:**
1. ✅ Extract version from tag
2. ✅ Verify version matches Cargo.toml
3. ✅ Extract changelog for this version
4. ✅ Create GitHub Release with:
   - Tag: v0.3.0
   - Title: v0.3.0 - DataFusion ABAP SQL
   - Body: Content from CHANGELOG.md
   - Auto-generated release notes from commits

**Result:** GitHub Release is published

### Step 3: Publish to crates.io (2-3 minutes)
**Trigger:** GitHub Release published (from Step 2)

**Workflow:** `.github/workflows/release.yml`

**Actions:**
1. ✅ Install ODBC dependencies
2. ✅ Verify version matches tag
3. ✅ Run tests
4. ✅ Build package
5. ✅ Publish to crates.io
6. ✅ Wait for crates.io processing
7. ✅ Verify package is live
8. ✅ Test installation
9. ✅ Post comment on GitHub Release

**Result:** Package live on crates.io!

## 📊 Complete Workflow Diagram

```
Developer                    GitHub Actions               crates.io
    |                              |                          |
    | 1. git tag v0.3.0            |                          |
    | 2. git push origin v0.3.0    |                          |
    |----------------------------->|                          |
    |                              |                          |
    |                        [CI Workflow]                    |
    |                              |                          |
    |                         Run Tests ✅                    |
    |                         Build Docs ✅                   |
    |                         Clippy ✅                       |
    |                              |                          |
    |                   [Tag Release Workflow]                |
    |                              |                          |
    |                    Verify Version ✅                    |
    |                    Extract Changelog                    |
    |                    Create GitHub Release ✅             |
    |                              |                          |
    |                              | (Release published)      |
    |                              |                          |
    |                     [Release Workflow]                  |
    |                              |                          |
    |                         Run Tests ✅                    |
    |                         Dry Run ✅                      |
    |                              |                          |
    |                              | cargo publish            |
    |                              |------------------------->|
    |                              |                          |
    |                              |          Package uploaded|
    |                              |<-------------------------|
    |                              |                          |
    |                         Verify ✅                       |
    |                         Test Install ✅                 |
    |                              |                          |
    |                    Post Comment on Release              |
    |<-----------------------------|                          |
    |                              |                          |
    | ✅ Done!                     |                          |
    | Package live at:             |                          |
    | crates.io/crates/            |                          |
    | datafusion-abap-sql          |                          |
```

## 🎬 Three Workflows Working Together

### 1. CI Workflow (ci.yml)
- **When:** Push to main/develop, PRs, or version tags
- **Purpose:** Quality checks
- **Duration:** 2-3 minutes

### 2. Tag Release Workflow (tag-release.yml) ⭐ NEW
- **When:** Version tag pushed (v*.*.*)
- **Purpose:** Create GitHub Release automatically
- **Duration:** 30 seconds

### 3. Release Workflow (release.yml)
- **When:** GitHub Release published
- **Purpose:** Publish to crates.io
- **Duration:** 2-3 minutes

**Total pipeline time:** ~5 minutes from tag push to crates.io

## ✨ What This Means for You

### Before (Manual Process)
```bash
# 20+ manual steps:
1. Run tests locally
2. Build documentation
3. Create git tag
4. Push tag
5. Go to GitHub UI
6. Click "Create Release"
7. Fill in title
8. Copy changelog
9. Publish release
10. Wait for it...
11. Run cargo login
12. Run cargo publish
13. Wait for upload
14. Verify on crates.io
15. Check docs.rs
16. Test installation
17. Post announcement
... etc
```

### After (Automated) ✅
```bash
# 4 simple steps:
git tag -a v0.3.0 -m "Release v0.3.0"
git push origin v0.3.0
# Wait 5 minutes
# Done! 🎉
```

## 🚀 Complete Release Checklist

### Before Tagging
- [ ] Update version in `Cargo.toml`
- [ ] Update `CHANGELOG.md` with version and changes
- [ ] Commit all changes
- [ ] Push to main
- [ ] Wait for CI to pass on main
- [ ] `CARGO_REGISTRY_TOKEN` secret is set

### Create Release
```bash
# Single command:
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure" && git push origin v0.3.0
```

### Monitor Progress
- [ ] Watch CI workflow: https://github.com/sat-infotech/datafusion-abap-sql/actions
- [ ] GitHub Release created automatically
- [ ] Release workflow publishes to crates.io
- [ ] Comment posted to release with links

### Verify Success (5 minutes later)
```bash
# Check crates.io
curl https://crates.io/api/v1/crates/datafusion-abap-sql | jq .crate.newest_version

# Test installation
cargo init test-project && cd test-project
cargo add datafusion-abap-sql@0.3.0
cargo build
```

## 🎯 Example: Releasing v0.3.0

```bash
# 1. Prepare release
vim Cargo.toml  # Change version = "0.3.0"
vim CHANGELOG.md  # Add v0.3.0 section
git add -A
git commit -m "chore: bump version to 0.3.0"
git push origin main

# 2. Wait for CI (check GitHub Actions)

# 3. Create and push tag
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"
git push origin v0.3.0

# 4. Watch automation (5 minutes)
# - CI runs on tag ✅
# - GitHub Release created ✅
# - Package published to crates.io ✅
# - Comment posted with links ✅

# 5. Verify (optional)
open https://crates.io/crates/datafusion-abap-sql
open https://docs.rs/datafusion-abap-sql/0.3.0
open https://github.com/sat-infotech/datafusion-abap-sql/releases/latest
```

## 📋 Workflow Triggers

| Workflow | Triggers On | Purpose |
|----------|-------------|---------|
| CI | Push to main/develop, PRs, tags | Quality checks |
| Tag Release | Version tags (v*.*.*) | Create GitHub Release |
| Release | GitHub Release published | Publish to crates.io |

## 🔍 Troubleshooting

### "CI failed on tag"
**Problem:** Tests failing when tag is pushed

**Solution:**
- Fix tests on main branch first
- Delete tag: `git tag -d v0.3.0 && git push origin :refs/tags/v0.3.0`
- Push fixes, wait for CI
- Recreate tag

### "GitHub Release not created"
**Problem:** Tag pushed but no release appears

**Solution:**
- Check workflow logs: Actions tab → "Create Release on Tag"
- Verify tag format is `v0.3.0` (not `0.3.0`)
- Ensure version in Cargo.toml matches

### "crates.io publish failed"
**Problem:** Release created but crates.io publish fails

**Solution:**
- Check release workflow logs
- Verify `CARGO_REGISTRY_TOKEN` secret exists
- Check token hasn't expired
- Ensure version not already published

### "Version mismatch"
**Problem:** Workflow fails with version mismatch

**Solution:**
```bash
# Update Cargo.toml to match tag
vim Cargo.toml  # version = "0.3.0"
git add Cargo.toml
git commit -m "fix: update version to match tag"
git push origin main

# Delete and recreate tag
git tag -d v0.3.0
git push origin :refs/tags/v0.3.0
git tag -a v0.3.0 -m "Release v0.3.0"
git push origin v0.3.0
```

## 🎊 Success Indicators

You'll know everything worked when:

1. ✅ **CI Workflow** - Green checkmark on tag
2. ✅ **GitHub Release** - Appears at `/releases` with changelog
3. ✅ **Release Workflow** - Green checkmark
4. ✅ **Comment on Release** - Links to crates.io and docs.rs
5. ✅ **crates.io** - Package version visible
6. ✅ **docs.rs** - Documentation built (may take 5-10 min)

## 🎁 Benefits

| Benefit | Before | After |
|---------|--------|-------|
| **Time** | 20+ minutes | 1 minute (+ 5 min automation) |
| **Steps** | 15-20 manual steps | 1 command |
| **Errors** | Easy to forget steps | Automated checks |
| **Consistency** | Manual, varies | Same every time |
| **Testing** | Optional | Always runs |
| **Documentation** | Manual updates | Auto-extracted from CHANGELOG |

## 📚 Related Documentation

- [RELEASE_SETUP.md](RELEASE_SETUP.md) - Quick setup guide
- [AUTOMATED_RELEASE.md](AUTOMATED_RELEASE.md) - Detailed automation docs
- [CRATES_IO_SETUP.md](CRATES_IO_SETUP.md) - crates.io overview

## 🎯 Quick Reference

```bash
# Complete release in one line:
git tag -a v0.3.0 -m "Release v0.3.0" && git push origin v0.3.0

# Monitor progress:
open https://github.com/sat-infotech/datafusion-abap-sql/actions

# Verify after 5 minutes:
open https://crates.io/crates/datafusion-abap-sql
open https://docs.rs/datafusion-abap-sql/0.3.0
```

---

**You now have a world-class automated release pipeline! 🚀**

**Next release takes just 1 minute of your time!**
