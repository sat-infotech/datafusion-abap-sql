# Automated Release to crates.io

This project uses GitHub Actions to automatically publish to crates.io when you create a GitHub Release.

## Setup (One-Time)

### 1. Get Your crates.io API Token

1. Go to https://crates.io/me
2. Click on "Account Settings"
3. Scroll down to "API Tokens"
4. Click "New Token"
5. Name it: `github-actions-datafusion-abap-sql`
6. Copy the token (you'll only see it once!)

### 2. Add Token to GitHub Secrets

1. Go to your repository: https://github.com/sat-infotech/datafusion-abap-sql
2. Click "Settings" (top menu)
3. In left sidebar, click "Secrets and variables" → "Actions"
4. Click "New repository secret"
5. Name: `CARGO_REGISTRY_TOKEN`
6. Value: Paste your crates.io API token
7. Click "Add secret"

### 3. Verify Setup

The secret should now appear in your repository secrets list as:
- `CARGO_REGISTRY_TOKEN` (created on [date])

## How to Release

### Automated Release Process (Recommended)

**Step 1: Prepare the release**
```bash
# Update version in Cargo.toml
# Update CHANGELOG.md
# Commit all changes
git add -A
git commit -m "chore: bump version to 0.3.0"
git push origin main

# Wait for CI to pass
```

**Step 2: Create a Git tag**
```bash
# Create annotated tag
git tag -a v0.3.0 -m "Release v0.3.0 - Aggregate pushdown infrastructure"

# Push tag to GitHub
git push origin v0.3.0
```

**Step 3: Create GitHub Release**
1. Go to: https://github.com/sat-infotech/datafusion-abap-sql/releases/new
2. Click "Choose a tag" → Select `v0.3.0`
3. Release title: `v0.3.0 - Aggregate Pushdown Infrastructure`
4. Description: Copy from CHANGELOG.md
5. Click "Publish release"

**Step 4: Automation takes over! 🎉**

The GitHub Action will automatically:
1. ✅ Verify version matches tag
2. ✅ Install dependencies
3. ✅ Run tests
4. ✅ Publish to crates.io
5. ✅ Post success comment
6. ✅ Verify publication
7. ✅ Test installation

**Step 5: Monitor progress**

Watch the workflow: https://github.com/sat-infotech/datafusion-abap-sql/actions

You'll see:
- "Release" workflow running
- If successful, a comment will be added to your release
- Package will be live on crates.io in 2-3 minutes

### Manual Release Process (Backup)

If automation fails or you prefer manual control:

```bash
# Login to crates.io
cargo login

# Publish
cargo publish

# Create GitHub release manually (optional)
```

## What the Automation Does

### 1. Version Verification
Ensures the git tag version matches `Cargo.toml` version:
```bash
# Git tag: v0.3.0
# Cargo.toml: version = "0.3.0"
# ✅ Must match!
```

### 2. Quality Checks
- Runs all unit tests
- Verifies package can be built
- Runs `cargo publish --dry-run`

### 3. Publication
- Publishes to crates.io using `CARGO_REGISTRY_TOKEN`
- Waits for processing
- Verifies package is live

### 4. Verification
- Checks package appears on crates.io
- Tests installation in a fresh project
- Posts success comment to GitHub release

## Workflow Triggers

The release workflow runs when:
- ✅ A GitHub Release is **published**
- ❌ Not on drafts
- ❌ Not on pre-releases (unless you want to support those)

To modify triggers, edit `.github/workflows/release.yml`:
```yaml
on:
  release:
    types: [published]  # or [created, published, prereleased]
```

## Troubleshooting

### "CARGO_REGISTRY_TOKEN not set"

**Problem:** Secret is missing or incorrectly named.

**Solution:**
1. Verify secret name is exactly: `CARGO_REGISTRY_TOKEN`
2. Check it exists in Settings → Secrets and variables → Actions
3. Regenerate token on crates.io if needed

### "Version mismatch"

**Problem:** Git tag doesn't match Cargo.toml version.

**Solution:**
```bash
# If tag is wrong, delete and recreate
git tag -d v0.3.0
git push origin :refs/tags/v0.3.0

# Update version in Cargo.toml
# Then recreate tag
git tag -a v0.3.0 -m "Release v0.3.0"
git push origin v0.3.0
```

### "crate already exists"

**Problem:** Version already published to crates.io.

**Solution:**
- You cannot republish the same version
- Bump version to 0.3.1 and create new release
- Or use `cargo yank` if needed to remove bad version

### Tests fail in CI

**Problem:** Tests pass locally but fail in GitHub Actions.

**Solution:**
1. Check ODBC dependencies are installed in workflow
2. Verify tests don't require network/database access
3. Run `cargo test --lib --bins` locally to match CI

### Documentation fails to build on docs.rs

**Problem:** Docs build locally but fail on docs.rs.

**Solution:**
1. Check all dependencies are from crates.io (no git deps)
2. Ensure `cargo doc --no-deps` works locally
3. Add metadata if needed:
   ```toml
   [package.metadata.docs.rs]
   all-features = true
   ```

## Release Checklist

Before creating a GitHub Release:

- [ ] Version updated in `Cargo.toml`
- [ ] `CHANGELOG.md` updated with release notes
- [ ] All tests passing locally: `cargo test --all`
- [ ] Documentation builds: `cargo doc --no-deps`
- [ ] CI is green on main branch
- [ ] Git tag created and pushed
- [ ] `CARGO_REGISTRY_TOKEN` secret is set

After creating GitHub Release:

- [ ] Watch GitHub Actions workflow complete
- [ ] Verify package on crates.io (2-3 min)
- [ ] Check docs.rs builds (5-10 min)
- [ ] Test installation: `cargo add datafusion-abap-sql@0.3.0`
- [ ] Update dependent projects (if any)

## Security Notes

### Token Security

- ✅ Token is stored as GitHub Secret (encrypted)
- ✅ Token is only exposed to workflow environment
- ✅ Token has limited scope (publish only)
- ⚠️ Never commit token to git
- ⚠️ Rotate token if compromised

### Permissions

The workflow requires:
- `contents: write` - To read repository and create releases
- `issues: write` - To post comments on releases

These are granted by default for release events.

## Alternative Approaches

### 1. Manual Release (Most Control)
```bash
cargo publish
# Then create GitHub release manually
```

### 2. Release on Git Tag (Not Recommended)
Publish on tag push instead of release:
```yaml
on:
  push:
    tags:
      - 'v*'
```

**Downside:** No GitHub release notes

### 3. Release from Branch (Dangerous)
Publish on merge to main:
```yaml
on:
  push:
    branches: [main]
```

**Downside:** Publishes on every merge, no version control

## Best Practices

### Version Naming
- Use semantic versioning: `MAJOR.MINOR.PATCH`
- Tag format: `v0.3.0` (with 'v' prefix)
- Cargo.toml: `0.3.0` (without 'v')

### Release Notes
Keep CHANGELOG.md updated with:
- New features
- Bug fixes
- Breaking changes
- Deprecations
- Security updates

### Testing Before Release
Always test locally:
```bash
cargo clean
cargo build --release
cargo test --all
cargo publish --dry-run
```

### Release Frequency
- Patch releases (0.3.x): Bug fixes, weekly if needed
- Minor releases (0.x.0): New features, monthly
- Major releases (x.0.0): Breaking changes, quarterly

## Examples

### Successful Release Output

```
✅ Release v0.3.0 published successfully!

Jobs completed:
  - publish-crate: ✅ Succeeded (45s)
  - verify-publish: ✅ Succeeded (1m 20s)

Package: https://crates.io/crates/datafusion-abap-sql/0.3.0
Documentation: https://docs.rs/datafusion-abap-sql/0.3.0
```

### Failed Release (Version Mismatch)

```
❌ Release workflow failed

Error: Version mismatch!
Git tag is v0.3.0 but Cargo.toml has 0.2.0

Fix: Update Cargo.toml version to 0.3.0
```

## Support

If you encounter issues:
1. Check workflow logs: https://github.com/sat-infotech/datafusion-abap-sql/actions
2. Review this guide
3. Check crates.io status: https://status.crates.io
4. Open issue: https://github.com/sat-infotech/datafusion-abap-sql/issues

---

**Ready to release?**

1. Set up `CARGO_REGISTRY_TOKEN` secret
2. Create git tag
3. Create GitHub release
4. Watch the magic happen! ✨
