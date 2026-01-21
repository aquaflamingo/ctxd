# Release Checklist

This document outlines the release process for `ctxd`.

## Pre-Release Checklist

### Code Quality
- [ ] All tests passing locally (`cd ctxd-core && cargo test`)
- [ ] All integration tests passing (`cargo test --test integration_tests`)
- [ ] No clippy warnings (`cargo clippy --all-targets --all-features`)
- [ ] Code formatted (`cargo fmt --all -- --check`)
- [ ] No compiler warnings in release mode (`cargo build --release`)
- [ ] Benchmarks run successfully (`cargo bench`)

### Documentation
- [ ] README.md is up to date
- [ ] INSTALL.md is accurate
- [ ] MIGRATION.md reflects latest changes
- [ ] CHANGELOG.md updated with new version
- [ ] RUSTMIG.md status updated
- [ ] API documentation complete (`cargo doc --no-deps --open`)
- [ ] All code examples in docs are tested

### Version Updates
- [ ] Update version in `ctxd-core/Cargo.toml`
- [ ] Update version in `CHANGELOG.md`
- [ ] Update "Last Updated" dates in documentation
- [ ] Update version references in INSTALL.md
- [ ] Update version references in MIGRATION.md

### Testing
- [ ] Test on macOS (ARM64)
- [ ] Test on macOS (x64) - if available
- [ ] Test on Linux (x64)
- [ ] Test on Windows (x64) - if available
- [ ] Test with sample codebases (small, medium, large)
- [ ] Compare performance with Python version
- [ ] Verify ONNX model loading works
- [ ] Test all CLI commands (`init`, `index`, `search`, `status`, `clean`, `version`)

## Release Process

### 1. Prepare Release Branch

```bash
# Create release branch
git checkout -b release/v0.1.0

# Update version in Cargo.toml
cd ctxd-core
# Edit version in Cargo.toml

# Update Cargo.lock
cargo update -p ctxd-core

# Run all tests
cargo test --all-features
cargo test --test integration_tests
cargo clippy --all-targets --all-features

# Commit changes
git add Cargo.toml Cargo.lock
git commit -m "Bump version to 0.1.0"
```

### 2. Update CHANGELOG

```bash
# Edit CHANGELOG.md
# - Move unreleased changes to new version section
# - Add release date
# - Update version links at bottom

git add CHANGELOG.md
git commit -m "Update CHANGELOG for v0.1.0"
```

### 3. Create and Push Tag

```bash
# Create annotated tag
git tag -a v0.1.0 -m "Release v0.1.0 - Production Ready

Highlights:
- 5-50x faster than Python version
- Full feature parity
- 97 tests, comprehensive validation
- Complete documentation

See CHANGELOG.md for full details."

# Push tag (triggers release workflow)
git push origin v0.1.0
```

### 4. Monitor Release Workflow

1. Go to: https://github.com/ctxd/ctxd/actions
2. Watch the "Release" workflow
3. Verify builds complete for all platforms:
   - Linux x64 (glibc)
   - Linux x64 (musl)
   - macOS x64
   - macOS ARM64
   - Windows x64

### 5. Verify GitHub Release

1. Go to: https://github.com/ctxd/ctxd/releases
2. Verify release v0.1.0 exists
3. Verify all artifacts uploaded:
   - `ctxd-linux-x64.tar.gz`
   - `ctxd-linux-x64-musl.tar.gz`
   - `ctxd-macos-x64.tar.gz`
   - `ctxd-macos-arm64.tar.gz`
   - `ctxd-windows-x64.exe.zip`
4. Edit release notes if needed (auto-generated from tag message)

### 6. Publish to crates.io

```bash
# Ensure CARGO_REGISTRY_TOKEN is set (or workflow did this automatically)
cd ctxd-core

# Dry run
cargo publish --dry-run

# Publish (if workflow didn't already)
cargo publish
```

Verify at: https://crates.io/crates/ctxd

### 7. Generate Homebrew Formula

```bash
cd homebrew/
./generate-formula.sh 0.1.0

# Review generated formula
cat ctxd.rb

# Test locally
brew install --build-from-source ./ctxd.rb
ctxd --version
brew uninstall ctxd
```

### 8. Publish to Homebrew Tap

```bash
# Clone tap repository
git clone https://github.com/ctxd/homebrew-tap.git
cd homebrew-tap

# Copy formula
cp /path/to/ctxd/homebrew/ctxd.rb Formula/

# Commit and push
git add Formula/ctxd.rb
git commit -m "ctxd v0.1.0"
git push
```

### 9. Test Installation from All Sources

**Pre-built binary**:
```bash
curl -L https://github.com/ctxd/ctxd/releases/download/v0.1.0/ctxd-macos-arm64.tar.gz | tar xz
./ctxd --version
```

**Cargo**:
```bash
cargo install ctxd
ctxd --version
```

**Homebrew** (if tap published):
```bash
brew tap ctxd/tap
brew install ctxd
ctxd --version
```

### 10. Merge Release Branch

```bash
# Switch to main branch
git checkout main

# Merge release branch
git merge release/v0.1.0

# Push to main
git push origin main

# Delete release branch
git branch -d release/v0.1.0
```

## Post-Release

### Announce Release

- [ ] GitHub Discussions announcement
- [ ] Update main README with release info
- [ ] Social media announcement (if applicable)
- [ ] Update project website (if exists)

### Monitor

- [ ] Watch for issue reports
- [ ] Monitor download counts
- [ ] Check CI/CD status
- [ ] Review user feedback

### Prepare for Next Release

- [ ] Create "Unreleased" section in CHANGELOG
- [ ] Update roadmap if needed
- [ ] Plan next features/improvements

## Hotfix Process

For urgent fixes after release:

```bash
# Create hotfix branch from tag
git checkout -b hotfix/v0.1.1 v0.1.0

# Make fixes
# ... edit files ...

# Test thoroughly
cargo test --all-features

# Update version to 0.1.1
# Edit ctxd-core/Cargo.toml
cargo update -p ctxd-core

# Update CHANGELOG
# Edit CHANGELOG.md

# Commit
git commit -am "Hotfix: describe fix"

# Tag
git tag -a v0.1.1 -m "Hotfix release v0.1.1"

# Push
git push origin v0.1.1

# Merge to main
git checkout main
git merge hotfix/v0.1.1
git push origin main
```

## Rollback

If a release has critical issues:

1. **Mark release as pre-release** on GitHub
2. **Add warning** to release notes
3. **Create hotfix** (see above)
4. **Notify users** via discussions/issues

## Release Schedule

- **Major releases** (x.0.0): Every 3-6 months
- **Minor releases** (0.x.0): Every 1-2 months
- **Patch releases** (0.0.x): As needed for bug fixes

## Version Numbering

Following Semantic Versioning (semver.org):

- **MAJOR** (x.0.0): Breaking changes
- **MINOR** (0.x.0): New features, backwards compatible
- **PATCH** (0.0.x): Bug fixes, backwards compatible

Examples:
- `0.1.0` → `0.2.0`: New search filters (backwards compatible)
- `0.1.0` → `1.0.0`: Changed CLI argument syntax (breaking)
- `0.1.0` → `0.1.1`: Fixed crash bug (patch)

## Checklist Template

Copy this for each release:

```markdown
## Release v0.X.Y Checklist

**Pre-Release**
- [ ] All tests passing
- [ ] Documentation updated
- [ ] Version bumped
- [ ] CHANGELOG updated

**Release**
- [ ] Tag created and pushed
- [ ] GitHub release created
- [ ] Artifacts uploaded
- [ ] Published to crates.io
- [ ] Homebrew formula updated

**Post-Release**
- [ ] Announcement posted
- [ ] Installation verified
- [ ] Monitoring setup
```

---

**Last Updated**: 2026-01-19
