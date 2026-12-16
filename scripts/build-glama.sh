#!/usr/bin/env bash
set -euo pipefail

# Build the headless MCP server binary (`agon-mcp`) inside a minimal Linux container
# without pulling in macOS GUI, wgpu, audio, or Ruffle dependencies.

if ! command -v cc >/dev/null 2>&1; then
  apt-get update
  apt-get install -y --no-install-recommends build-essential
fi

if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal
  export PATH="/root/.cargo/bin:$PATH"
fi

BUILD_DIR="$(mktemp -d)"
trap 'rm -rf "$BUILD_DIR"' EXIT

mkdir -p "$BUILD_DIR/crates"
cp -R crates/game-mcp "$BUILD_DIR/crates/game-mcp"
cp -R skills "$BUILD_DIR/skills"

cat > "$BUILD_DIR/Cargo.toml" <<'EOF'
[workspace]
members = ["crates/game-mcp"]
resolver = "3"

[workspace.package]
edition = "2024"
rust-version = "1.100"
license = "MIT"
version = "0.1.0"
EOF

cargo build --release --manifest-path "$BUILD_DIR/Cargo.toml" -p game-mcp --bin agon-mcp
install -m 755 "$BUILD_DIR/target/release/agon-mcp" /usr/local/bin/agon-mcp

rm -rf /root/.cargo /root/.rustup /var/lib/apt/lists/*
