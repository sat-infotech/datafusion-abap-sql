# Quick Release Setup Guide

## 🎯 Goal
Set up automated publishing to crates.io via GitHub Actions.

## ⚡ Quick Setup (5 minutes)

### Step 1: Get crates.io API Token (2 min)

1. **Login to crates.io:**
   - Go to https://crates.io/
   - Click "Log in with GitHub"

2. **Create API token:**
   - Visit https://crates.io/settings/tokens
   - Click "New Token"
   - **Name:** `github-actions-datafusion-abap-sql`
   - **Scopes:** Default (publish-update)
   - Click "Create"
   - **Copy the token** (you'll only see it once!)

### Step 2: Add Token to GitHub (2 min)

1. **Go to repository settings:**
   - Visit https://github.com/sat-infotech/datafusion-abap-sql/settings/secrets/actions

2. **Create new secret:**
   - Click "New repository secret"
   - **Name:** `CARGO_REGISTRY_TOKEN` (must be exactly this)
   - **Value:** Paste your crates.io token
   - Click "Add secret"

3. **Verify:**
   - You should see `CARGO_REGISTRY_TOKEN` in the list
   - Status: Available to workflows

### Step 3: Test the Setup (1 min)

You can test without actually publishing:

```bash
# 1. Create a test tag
git tag -a v0.0.1-test -m "Test release automation"
git push origin v0.0.1-test

# 2. Create a draft release on GitHub
# Go to: https://github.com/sat-infotech/datafusion-abap-sql/releases/new
# - Choose tag: v0.0.1-test
# - Mark as "This is a pre-release"
# - Save as draft (don't publish yet)

# 3. Check the workflow file exists
# Should be at: .github/workflows/release.yml

# 4. Clean up test tag
git tag -d v0.0.1-test
git push origin :refs/tags/v0.0.1-test
```

## ✅ Verification Checklist

Before your first real release:

- [ ] `CARGO_REGISTRY_TOKEN` secret is set in GitHub
- [ ] `.github/workflows/release.yml` file exists
- [ ] CI is passing on main branch
- [ ] Version in `Cargo.toml` is 0.3.0
- [ ] `CHANGELOG.md` is up to date

## 🚀 Your First Release

When ready to publish v0.3.0:

### Method 1: Automated (Recommended)

```bash
# 1. Ensure everything is committed
git status  # Should be clean

# 2. Create and push tag
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"
git push origin v0.3.0

# 3. Create GitHub Release
# Go to: https://github.com/sat-infotech/datafusion-abap-sql/releases/new
# - Choose tag: v0.3.0
# - Title: "v0.3.0 - Aggregate Pushdown Infrastructure"
# - Description: Copy from CHANGELOG.md
# - Click "Publish release"

# 4. Watch automation
# Go to: https://github.com/sat-infotech/datafusion-abap-sql/actions
# The "Release" workflow will start automatically
# Wait ~2-3 minutes for completion

# 5. Verify on crates.io
# Visit: https://crates.io/crates/datafusion-abap-sql
# Should show version 0.3.0
```

### Method 2: Manual (Backup)

If automation fails:

```bash
cargo login  # Enter your token
cargo publish
```

## 🎊 Success!

After successful release, you'll see:
- ✅ Package on crates.io: https://crates.io/crates/datafusion-abap-sql
- ✅ Documentation on docs.rs (5-10 min): https://docs.rs/datafusion-abap-sql/0.3.0
- ✅ GitHub release with automated comment
- ✅ Green checkmark on release workflow

Users can now install with:
```bash
cargo add datafusion-abap-sql
```

## 🔧 Troubleshooting

### "Secret not found"

**Problem:** Workflow can't find `CARGO_REGISTRY_TOKEN`

**Fix:**
1. Check secret name is exactly: `CARGO_REGISTRY_TOKEN` (case-sensitive)
2. Verify it's in Settings → Secrets and variables → Actions
3. Not in Dependabot secrets or Codespaces secrets

### "Invalid token"

**Problem:** Token is incorrect or expired

**Fix:**
1. Go to https://crates.io/settings/tokens
2. Revoke old token
3. Create new token
4. Update GitHub secret with new value

### "Version already exists"

**Problem:** Trying to publish same version twice

**Fix:**
- Bump version to 0.3.1
- Or use different approach (can't republish same version)

### "Tests failed"

**Problem:** CI tests failing in release workflow

**Fix:**
1. Run `cargo test --all` locally
2. Fix any failing tests
3. Push fixes to main
4. Delete and recreate release

## 📚 More Information

- **Full automation guide:** [AUTOMATED_RELEASE.md](AUTOMATED_RELEASE.md)
- **Manual publishing:** [PUBLISHING.md](PUBLISHING.md)
- **Pre-publish checklist:** [PRE_PUBLISH_CHECKLIST.md](PRE_PUBLISH_CHECKLIST.md)

## 🆘 Need Help?

1. Check workflow logs: https://github.com/sat-infotech/datafusion-abap-sql/actions
2. Review error messages in workflow output
3. Test locally: `cargo publish --dry-run`
4. Open issue if stuck

---

**Time to first release:** ~5 minutes to set up, then 2-3 minutes per release after that!

**You're ready to ship! 🚀**
