#!/bin/sh
# nvidia-nim-mcp installer: downloads the binary for this OS/CPU from GitHub Releases and registers it with Claude Code.
#   curl -fsSL https://raw.githubusercontent.com/muhammedkalender/nvidia-nim-mcp/main/scripts/install.sh | sh
set -eu

REPO="${NIM_MCP_REPO:-muhammedkalender/nvidia-nim-mcp}"
VERSION="${NIM_MCP_VERSION:-latest}"
BIN_DIR="${NIM_MCP_BIN_DIR:-$HOME/.local/bin}"

case "$(uname -s)" in
  Linux) os=unknown-linux-musl ;;
  Darwin) os=apple-darwin ;;
  *) echo "Unsupported OS: $(uname -s) (use install.ps1 on Windows)" >&2; exit 1 ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arch=x86_64 ;;
  arm64 | aarch64) arch=aarch64 ;;
  *) echo "Unsupported architecture: $(uname -m)" >&2; exit 1 ;;
esac
asset="nvidia-nim-mcp-$arch-$os.tar.gz"

if [ "$VERSION" = latest ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

echo "Downloading $base/$asset"
curl -fsSL "$base/$asset" -o "$tmp/$asset"
if curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS" 2>/dev/null; then
  expected="$(grep " $asset\$" "$tmp/SHA256SUMS" | cut -d' ' -f1)"
  if command -v sha256sum >/dev/null; then actual="$(sha256sum "$tmp/$asset" | cut -d' ' -f1)"
  else actual="$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)"; fi
  [ "$expected" = "$actual" ] || { echo "SHA256 mismatch!" >&2; exit 1; }
fi

tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$BIN_DIR"
install -m 755 "$tmp/nvidia-nim-mcp" "$BIN_DIR/nvidia-nim-mcp"
[ "$(uname -s)" = Darwin ] && xattr -d com.apple.quarantine "$BIN_DIR/nvidia-nim-mcp" 2>/dev/null || true
echo "Installed: $BIN_DIR/nvidia-nim-mcp"

# Attach the key prompt to the terminal (stdin is a pipe under curl | sh).
if [ -r /dev/tty ]; then
  "$BIN_DIR/nvidia-nim-mcp" install </dev/tty
else
  "$BIN_DIR/nvidia-nim-mcp" install
fi
