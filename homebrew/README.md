# Homebrew Distribution

This directory contains files for distributing `ctxd` via Homebrew.

## Files

- **`ctxd.rb.template`**: Template formula for Homebrew
- **`generate-formula.sh`**: Script to generate the formula with correct SHA256 hashes
- **`README.md`**: This file

## Generating a Homebrew Formula

After creating a new GitHub release:

```bash
cd homebrew/
./generate-formula.sh 0.1.0  # Replace with your version
```

This will:
1. Download release artifacts from GitHub
2. Calculate SHA256 hashes
3. Generate `ctxd.rb` with correct hashes

## Testing the Formula Locally

```bash
# Install from local formula
brew install --build-from-source ./ctxd.rb

# Test
ctxd --version

# Uninstall
brew uninstall ctxd
```

## Publishing to Homebrew Tap

### Step 1: Create a Tap Repository

Create a GitHub repository named `homebrew-tap` in the `ctxd` organization:

```bash
# Clone the tap repository
git clone https://github.com/ctxd/homebrew-tap.git
cd homebrew-tap

# Create Formula directory
mkdir -p Formula
```

### Step 2: Add the Formula

```bash
# Copy the generated formula
cp /path/to/ctxd/homebrew/ctxd.rb Formula/

# Commit and push
git add Formula/ctxd.rb
git commit -m "Add ctxd v0.1.0"
git push
```

### Step 3: Users Can Install

```bash
# Add the tap
brew tap ctxd/tap

# Install ctxd
brew install ctxd
```

## Publishing to Homebrew Core (Optional)

For wider distribution, you can submit to Homebrew core:

### Requirements
- Stable URL (GitHub releases)
- Active maintenance
- Significant user base
- Pass `brew audit --strict --online`

### Steps

1. **Fork Homebrew core**:
   ```bash
   cd $(brew --repo homebrew/core)
   hub fork
   ```

2. **Add formula**:
   ```bash
   cp ctxd.rb $(brew --repo homebrew/core)/Formula/
   cd $(brew --repo homebrew/core)
   git add Formula/ctxd.rb
   git commit -m "ctxd 0.1.0 (new formula)"
   ```

3. **Test thoroughly**:
   ```bash
   brew install --build-from-source ctxd
   brew test ctxd
   brew audit --strict --online ctxd
   ```

4. **Open Pull Request**:
   ```bash
   hub pull-request
   ```

See [How to Open a Homebrew Pull Request](https://docs.brew.sh/How-To-Open-a-Homebrew-Pull-Request) for details.

## Updating the Formula

For new releases:

```bash
# Generate new formula
./generate-formula.sh 0.2.0

# Update tap
cp ctxd.rb /path/to/homebrew-tap/Formula/
cd /path/to/homebrew-tap
git add Formula/ctxd.rb
git commit -m "Update ctxd to v0.2.0"
git push
```

Users will get the update via:
```bash
brew update
brew upgrade ctxd
```

## Formula Template Variables

The template uses these placeholders:
- `0.1.0`: Version number
- `UPDATE_WITH_ACTUAL_SHA256_FOR_ARM64`: macOS ARM64 tarball SHA256
- `UPDATE_WITH_ACTUAL_SHA256_FOR_X64`: macOS x64 tarball SHA256
- `UPDATE_WITH_ACTUAL_SHA256_FOR_LINUX`: Linux x64 tarball SHA256

The generation script automatically replaces these.

## Testing Checklist

Before publishing:

- [ ] `brew install --build-from-source ./ctxd.rb` succeeds
- [ ] `brew test ctxd` passes
- [ ] `brew audit --strict --online ctxd` passes
- [ ] `ctxd --version` shows correct version
- [ ] `ctxd init` creates `.ctxd/config.toml`
- [ ] `ctxd index` works on sample directory
- [ ] `ctxd search "test"` returns results

## Troubleshooting

### SHA256 mismatch
Re-run `generate-formula.sh` to regenerate hashes.

### Download fails
Ensure the GitHub release exists and artifacts are uploaded.

### Formula validation fails
Run `brew audit --strict --online ctxd` to see issues.

## Resources

- [Homebrew Formula Cookbook](https://docs.brew.sh/Formula-Cookbook)
- [Homebrew Acceptable Formulae](https://docs.brew.sh/Acceptable-Formulae)
- [Homebrew Python Cookbook](https://docs.brew.sh/Python-for-Formula-Authors)

---

**Last Updated**: 2026-01-19
