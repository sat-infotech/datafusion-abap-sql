# Workflow Troubleshooting Guide

## 🔍 Current Status

Based on the workflow failure in the screenshot:

**Problem:** The "Create GitHub Release" workflow failed with:
- Error: `Process completed with exit code 1`
- Warning: Node.js 20 deprecation warning

**Root Cause:** Using outdated action version (`softprops/action-gh-release@v1`)

## ✅ Fix Applied

Updated `.github/workflows/tag-release.yml`:
- Changed from `softprops/action-gh-release@v1` to `v2`
- Added tag format validation
- Added better error messages

## 🧹 Cleanup Needed

There are old tags that may have triggered failed workflows:

```bash
# Check existing tags
git tag -l

# Output shows:
# v0.3.0
# v0.3.1
```

These tags were created before the workflows were properly configured.

### Option 1: Delete Old Tags and Start Fresh

```bash
# Delete tags locally
git tag -d v0.3.0
git tag -d v0.3.1

# Delete tags on GitHub
git push origin :refs/tags/v0.3.0
git push origin :refs/tags/v0.3.1

# Clean up any failed GitHub Releases manually:
# Visit: https://github.com/sat-infotech/datafusion-abap-sql/releases
# Delete any draft or failed releases
```

### Option 2: Keep Tags, Test with New Version

```bash
# Just create a new tag for testing
git tag -a v0.3.2-test -m "Test release automation"
git push origin v0.3.2-test

# Watch workflows at:
# https://github.com/sat-infotech/datafusion-abap-sql/actions

# If successful, delete test tag:
git tag -d v0.3.2-test
git push origin :refs/tags/v0.3.2-test
```

## 🧪 Testing the Fixed Workflow

### Step 1: Verify Latest Changes

```bash
# Ensure you have the latest
git pull origin main

# Verify workflow files exist
ls -la .github/workflows/
# Should show:
# - ci.yml
# - release.yml
# - tag-release.yml
```

### Step 2: Create Test Tag

```bash
# Create a test tag
git tag -a v0.3.2-test -m "Test automated release"
git push origin v0.3.2-test
```

### Step 3: Monitor Workflows

Watch at: https://github.com/sat-infotech/datafusion-abap-sql/actions

You should see:
1. **CI** workflow (runs on tags)
2. **Create Release on Tag** workflow (new!)
3. **Release** workflow (if GitHub Release created successfully)

### Step 4: Check Results

**If successful:**
- ✅ CI passes
- ✅ GitHub Release created at `/releases`
- ✅ Release workflow runs (may fail without CARGO_REGISTRY_TOKEN, that's OK for testing)

**Clean up test:**
```bash
# Delete test tag
git tag -d v0.3.2-test
git push origin :refs/tags/v0.3.2-test

# Delete test release on GitHub UI
# Visit: https://github.com/sat-infotech/datafusion-abap-sql/releases
```

## 🐛 Common Issues

### Issue 1: "Process completed with exit code 1"

**Cause:** Old action version or missing GITHUB_TOKEN

**Fix:** 
- ✅ Already fixed by updating to v2
- GITHUB_TOKEN is automatically provided by GitHub Actions

### Issue 2: "Node.js 20 is deprecated"

**Cause:** Action using old Node.js version

**Fix:**
- ✅ Already fixed by updating to v2

### Issue 3: Workflow triggers on wrong events

**Cause:** Workflow ran on commit instead of tag

**Fix:**
- Workflow only triggers on `push: tags: v*.*.*`
- Ensure you're pushing an actual tag, not a branch named like a version

### Issue 4: Version mismatch

**Cause:** Tag version doesn't match Cargo.toml

**Fix:**
```bash
# Check current version in Cargo.toml
grep "^version" Cargo.toml

# Should match your tag without the 'v'
# Tag: v0.3.0 → Cargo.toml: version = "0.3.0"
```

### Issue 5: CHANGELOG not found

**Cause:** Workflow tries to extract changelog but can't find version

**Fix:**
- Ensure CHANGELOG.md has section: `## [0.3.0]` or `## 0.3.0`
- Or workflow will fallback to "Release version 0.3.0"

## 📊 Expected Workflow Sequence

When you push a tag like `v0.3.0`:

```
1. Git Tag Pushed
   └─> Triggers: ci.yml (on tags)
   └─> Triggers: tag-release.yml (on tags)

2. ci.yml runs (2-3 min)
   ├─ Install ODBC
   ├─ Run tests
   ├─ Run clippy
   ├─ Build docs
   └─ Build on 3 platforms

3. tag-release.yml runs (30 sec)
   ├─ Extract version
   ├─ Verify vs Cargo.toml
   ├─ Extract changelog
   └─> Creates GitHub Release

4. Release created triggers release.yml
   ├─ Verify version
   ├─ Run tests
   ├─ Publish to crates.io (needs CARGO_REGISTRY_TOKEN)
   ├─ Verify publication
   └─ Post comment
```

## 🎯 Checklist Before Real Release

Before creating the real v0.3.0 release:

- [ ] Workflow fix is merged to main (✅ Done in commit 2bb498c)
- [ ] CI is passing on main
- [ ] Old failed tags/releases cleaned up
- [ ] Test run completed successfully (optional)
- [ ] `CARGO_REGISTRY_TOKEN` secret is set in GitHub
- [ ] Version in Cargo.toml is correct (0.3.0)
- [ ] CHANGELOG.md has [0.3.0] section

## 🚀 Ready to Release

Once everything above is checked:

```bash
# For real release v0.3.0
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"
git push origin v0.3.0

# Or if v0.3.0 already exists, use v0.3.3:
git tag -a v0.3.3 -m "Release v0.3.3 - Aggregate pushdown infrastructure"
git push origin v0.3.3
```

## 🔗 Useful Commands

```bash
# List all tags
git tag -l

# List remote tags
git ls-remote --tags origin

# View tag details
git show v0.3.0

# Delete local tag
git tag -d v0.3.0

# Delete remote tag
git push origin :refs/tags/v0.3.0

# Check which commit a tag points to
git log --oneline -1 v0.3.0

# View workflow runs
# Visit: https://github.com/sat-infotech/datafusion-abap-sql/actions
```

## 📝 Notes

1. The workflow failure in the screenshot was from the old `v1` action
2. This has been fixed in commit `2bb498c`
3. Next tag push should work correctly
4. You may want to clean up old v0.3.0 and v0.3.1 tags since they were created before workflows were ready

---

**Next Steps:**

1. Clean up old tags (optional)
2. Test with a temporary tag (optional)
3. Set `CARGO_REGISTRY_TOKEN` secret
4. Create real release tag (v0.3.3 or clean up and reuse v0.3.0)
