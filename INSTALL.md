# Installing ctxd

This guide covers installation methods for `ctxd`, the high-performance Rust implementation of ctxd.

## Quick Start

### Pre-built Binaries (Recommended)

Download the latest binary for your platform from the [GitHub Releases](https://github.com/ctxd/ctxd/releases) page:

**Linux (x64)**
```bash
# glibc-based systems (Ubuntu, Debian, Fedora, etc.)
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-linux-x64.tar.gz | tar xz
sudo mv ctxd /usr/local/bin/

# musl-based systems (Alpine) or static binary
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-linux-x64-musl.tar.gz | tar xz
sudo mv ctxd /usr/local/bin/
```

**macOS (ARM64 - M1/M2/M3)**
```bash
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-macos-arm64.tar.gz | tar xz
sudo mv ctxd /usr/local/bin/
```

**macOS (Intel x64)**
```bash
curl -L https://github.com/ctxd/ctxd/releases/latest/download/ctxd-macos-x64.tar.gz | tar xz
sudo mv ctxd /usr/local/bin/
```

**Windows (x64)**
```powershell
# Download from GitHub Releases and extract
# Add the directory to your PATH
```

### Verify Installation

```bash
ctxd --version
```

---

## Installation Methods

### 1. Pre-built Binaries (Recommended)

The easiest way to install `ctxd` is to download a pre-built binary from the [Releases](https://github.com/ctxd/ctxd/releases) page.

**Advantages**:
- No build tools required
- Fastest installation
- Optimized for your platform

**Supported Platforms**:
- Linux x86_64 (glibc and musl)
- macOS x86_64 (Intel)
- macOS aarch64 (Apple Silicon)
- Windows x86_64

### 2. Cargo Install

If you have Rust installed, you can install directly from crates.io:

```bash
cargo install ctxd
```

**Requirements**:
- Rust 1.70+ (install from [rustup.rs](https://rustup.rs))

**Advantages**:
- Always get the latest version
- Automatically builds for your system
- Easy to update (`cargo install --force ctxd`)

### 3. Build from Source

For development or customization:

```bash
# Clone the repository
git clone https://github.com/ctxd/ctxd.git
cd ctxd/ctxd-core

# Build the release binary
cargo build --release --bin ctxd

# The binary will be at: target/release/ctxd
# Copy it to your PATH
sudo cp target/release/ctxd /usr/local/bin/
```

**Requirements**:
- Rust 1.70+ toolchain
- Git

**Build Options**:
```bash
# Optimized release build
cargo build --release

# Smaller binary (slower compile)
cargo build --profile release-small

# With Python bindings (for library usage)
cargo build --release --features python
```

### 4. Homebrew (Coming Soon)

```bash
brew install ctxd
```

---

## Platform-Specific Notes

### Linux

**glibc vs musl**:
- Use `ctxd-linux-x64` for most systems (Ubuntu, Debian, Fedora, CentOS, etc.)
- Use `ctxd-linux-x64-musl` for Alpine Linux or for a static binary

**Permissions**:
```bash
# Make binary executable
chmod +x ctxd

# Move to PATH (requires sudo)
sudo mv ctxd /usr/local/bin/

# Or install locally (no sudo required)
mkdir -p ~/.local/bin
mv ctxd ~/.local/bin/
# Add ~/.local/bin to your PATH in ~/.bashrc or ~/.zshrc
```

### macOS

**ARM64 vs x86_64**:
- M1/M2/M3 Macs: Use `ctxd-macos-arm64`
- Intel Macs: Use `ctxd-macos-x64`

**Gatekeeper**:
macOS may block the binary on first run. To allow it:
```bash
# Method 1: Remove quarantine attribute
xattr -d com.apple.quarantine ctxd

# Method 2: Allow in System Preferences
# System Preferences > Security & Privacy > General > "Allow Anyway"
```

### Windows

**PowerShell**:
```powershell
# Extract the downloaded ZIP
Expand-Archive ctxd-windows-x64.zip -DestinationPath C:\Program Files\ctxd\

# Add to PATH (run as Administrator)
[Environment]::SetEnvironmentVariable(
    "Path",
    [Environment]::GetEnvironmentVariable("Path", "Machine") + ";C:\Program Files\ctxd",
    "Machine"
)
```

**Windows Defender**:
Windows may flag the binary as unknown. Add an exception if needed.

---

## Post-Installation

### Verify Installation

```bash
# Check version
ctxd --version

# View help
ctxd --help
```

### Shell Completions

Generate shell completions for your shell:

```bash
# Bash
ctxd completions bash > ~/.bash_completion.d/ctxd

# Zsh
ctxd completions zsh > ~/.zfunc/_ctxd

# Fish
ctxd completions fish > ~/.config/fish/completions/ctxd.fish

# PowerShell
ctxd completions powershell > ctxd.ps1
```

*(Note: Completions feature is planned for a future release)*

### First Steps

1. **Initialize a repository**:
   ```bash
   cd /path/to/your/code
   ctxd init
   ```

2. **Index your codebase**:
   ```bash
   ctxd index
   ```

3. **Search**:
   ```bash
   ctxd search "authentication logic"
   ```

See the [Usage Guide](README.md#usage) for more details.

---

## Updating

### Pre-built Binaries
Download the latest release and replace your existing binary.

### Cargo
```bash
cargo install --force ctxd
```

### Check for Updates
```bash
ctxd version --check-latest
```

*(Note: Update checking is planned for a future release)*

---

## Uninstalling

```bash
# Remove the binary
sudo rm /usr/local/bin/ctxd

# Or if installed via cargo
cargo uninstall ctxd

# Remove indexed data (optional)
rm -rf ~/.ctxd
```

---

## Troubleshooting

### "Command not found"

Ensure the binary is in your PATH:
```bash
# Check PATH
echo $PATH

# Add to PATH (Linux/macOS)
export PATH="$PATH:$HOME/.local/bin"
```

### "Permission denied"

Make the binary executable:
```bash
chmod +x ctxd
```

### macOS: "Cannot be opened because the developer cannot be verified"

Remove the quarantine attribute:
```bash
xattr -d com.apple.quarantine ctxd
```

### Build Errors

Ensure you have Rust 1.70+:
```bash
rustc --version
rustup update
```

### Performance Issues

Try building with optimizations:
```bash
cargo build --release
```

Or use the optimized profile:
```bash
cargo build --profile release-small
```

---

## System Requirements

**Minimum**:
- 512 MB RAM
- 100 MB disk space
- 64-bit CPU

**Recommended**:
- 2 GB RAM (for large codebases)
- 500 MB disk space (for index storage)
- Multi-core CPU (for parallel indexing)

**Supported Operating Systems**:
- Linux: Ubuntu 18.04+, Debian 10+, Fedora 30+, CentOS 8+, Alpine 3.12+
- macOS: 10.15 (Catalina) or later
- Windows: Windows 10 or later

---

## Getting Help

- **Documentation**: [README.md](README.md)
- **Migration Guide**: [MIGRATION.md](MIGRATION.md)
- **Issues**: [GitHub Issues](https://github.com/ctxd/ctxd/issues)
- **Discussions**: [GitHub Discussions](https://github.com/ctxd/ctxd/discussions)

---

## Next Steps

- [Migration Guide](MIGRATION.md) - Migrating from Python ctxd
- [Usage Guide](README.md#usage) - Learn how to use ctxd
- [Configuration](ctxd-core/README.md#configuration) - Customize ctxd

---

**Last Updated**: 2026-01-19
