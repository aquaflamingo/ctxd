#!/bin/bash
# Generate Homebrew formula with correct SHA256 hashes
# Usage: ./generate-formula.sh <version>
#
# This script downloads release artifacts and computes SHA256 hashes
# to generate the final Homebrew formula.

set -e

if [ -z "$1" ]; then
    echo "Usage: $0 <version>"
    echo "Example: $0 0.1.0"
    exit 1
fi

VERSION="$1"
GITHUB_REPO="ctxd/ctxd"
BASE_URL="https://github.com/${GITHUB_REPO}/releases/download/v${VERSION}"

echo "Generating Homebrew formula for ctxd-rs v${VERSION}..."
echo

# Create temp directory for downloads
TEMP_DIR=$(mktemp -d)
trap "rm -rf $TEMP_DIR" EXIT

# Download and hash each artifact
echo "Downloading and hashing artifacts..."

# macOS ARM64
ARM64_URL="${BASE_URL}/ctxd-rs-macos-arm64.tar.gz"
echo "  Downloading: $ARM64_URL"
curl -sL "$ARM64_URL" -o "$TEMP_DIR/macos-arm64.tar.gz"
ARM64_SHA=$(shasum -a 256 "$TEMP_DIR/macos-arm64.tar.gz" | cut -d' ' -f1)
echo "  ARM64 SHA256: $ARM64_SHA"

# macOS x64
X64_URL="${BASE_URL}/ctxd-rs-macos-x64.tar.gz"
echo "  Downloading: $X64_URL"
curl -sL "$X64_URL" -o "$TEMP_DIR/macos-x64.tar.gz"
X64_SHA=$(shasum -a 256 "$TEMP_DIR/macos-x64.tar.gz" | cut -d' ' -f1)
echo "  x64 SHA256: $X64_SHA"

# Linux x64
LINUX_URL="${BASE_URL}/ctxd-rs-linux-x64.tar.gz"
echo "  Downloading: $LINUX_URL"
curl -sL "$LINUX_URL" -o "$TEMP_DIR/linux-x64.tar.gz"
LINUX_SHA=$(shasum -a 256 "$TEMP_DIR/linux-x64.tar.gz" | cut -d' ' -f1)
echo "  Linux SHA256: $LINUX_SHA"

echo
echo "Generating formula..."

# Read template and substitute values
FORMULA_FILE="ctxd-rs.rb"
cat ctxd-rs.rb.template | \
    sed "s/0.1.0/${VERSION}/g" | \
    sed "s/UPDATE_WITH_ACTUAL_SHA256_FOR_ARM64/${ARM64_SHA}/g" | \
    sed "s/UPDATE_WITH_ACTUAL_SHA256_FOR_X64/${X64_SHA}/g" | \
    sed "s/UPDATE_WITH_ACTUAL_SHA256_FOR_LINUX/${LINUX_SHA}/g" \
    > "$FORMULA_FILE"

echo "Formula generated: $FORMULA_FILE"
echo
echo "Next steps:"
echo "  1. Review the formula: cat $FORMULA_FILE"
echo "  2. Test locally: brew install --build-from-source ./$FORMULA_FILE"
echo "  3. Create tap: https://github.com/ctxd/homebrew-tap"
echo "  4. Submit to Homebrew core (optional)"
echo
echo "To publish to tap:"
echo "  cp $FORMULA_FILE /path/to/homebrew-tap/Formula/ctxd-rs.rb"
echo "  cd /path/to/homebrew-tap"
echo "  git add Formula/ctxd-rs.rb"
echo "  git commit -m 'ctxd-rs ${VERSION}'"
echo "  git push"
