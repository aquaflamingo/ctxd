.PHONY: help build build-release test install dev clean

help:
	@echo "ctxd-core Makefile"
	@echo ""
	@echo "Available targets:"
	@echo "  build         - Build Rust library (debug mode)"
	@echo "  build-release - Build Rust library (release mode)"
	@echo "  test          - Run Rust tests"
	@echo "  install       - Build and install Python wheel"
	@echo "  dev           - Install in development mode"
	@echo "  clean         - Clean build artifacts"
	@echo "  bench         - Run Rust benchmarks"

build:
	PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build

build-release:
	PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 cargo build --release

test:
	cargo test --no-default-features

install:
	PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin build --release
	@echo "Wheel built in target/wheels/"
	@echo "Install with: pip install target/wheels/ctxd_core-*.whl"

dev:
	PYO3_USE_ABI3_FORWARD_COMPATIBILITY=1 maturin develop

clean:
	cargo clean
	rm -rf target/
	rm -rf dist/
	rm -rf *.egg-info

bench:
	cargo bench --no-default-features
