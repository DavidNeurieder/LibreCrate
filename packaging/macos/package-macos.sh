#!/usr/bin/env bash
#
# Package the macOS arm64 desktop GUI and CLI into a portable zip.
#
# Usage:
#   packaging/macos/package-macos.sh [--version <version>]
#
# Input:
#   vault-native/target/release/librecrate-gui
#   vault-native/target/release/librecrate
#
# Output:
#   out/releases/librecrate-macos-aarch64.zip
#
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
VERSION="$(grep '^version' "$REPO_ROOT/vault-native/gui/Cargo.toml" | head -1 | sed 's/.*"\(.*\)"/\1/')"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --version) VERSION="$2"; shift 2 ;;
        *) echo "Unknown arg: $1"; exit 1 ;;
    esac
done

arch="$(uname -m)"
if [[ "$arch" != "arm64" ]]; then
    echo "ERROR: This package expects macOS arm64 (Apple Silicon), got $arch" >&2
    exit 1
fi

BIN_DIR="$REPO_ROOT/vault-native/target/release"
STAGE_DIR="$REPO_ROOT/out/releases/librecrate-macos-aarch64"
ZIP="$REPO_ROOT/out/releases/librecrate-macos-aarch64.zip"

for bin in librecrate-gui librecrate; do
    if [[ ! -f "$BIN_DIR/$bin" ]]; then
        echo "ERROR: Binary not found at $BIN_DIR/$bin" >&2
        exit 1
    fi
done

echo "=== Packaging macOS arm64 (v$VERSION) ==="
rm -rf "$STAGE_DIR" "$ZIP"
mkdir -p "$STAGE_DIR" "$REPO_ROOT/out/releases"

cp "$BIN_DIR/librecrate-gui" "$STAGE_DIR/"
cp "$BIN_DIR/librecrate" "$STAGE_DIR/"
cp "$REPO_ROOT/LICENSE" "$STAGE_DIR/"
cp "$REPO_ROOT/README.md" "$STAGE_DIR/"

cat > "$STAGE_DIR/INSTALL.txt" << EOF
LibreCrate v$VERSION — macOS (arm64 / Apple Silicon)

Binaries:
  librecrate-gui  Desktop GUI (Iced)
  librecrate      CLI with interactive REPL

Usage:
  Copy both binaries to /usr/local/bin/ (or anywhere on your PATH), then run
  librecrate-gui. Gatekeeper may quarantine unsigned downloads; remove the
  quarantine attribute with:
    xattr -d com.apple.quarantine /path/to/librecrate-gui

The vault is stored under ~/Library/Application Support/librecrate/vault
(config under ~/Library/Application Support/librecrate/config.toml) unless you
choose another location on the first-run screen.

Backups are compatible with LibreCrate on Linux, Windows, and Android.
EOF

(cd "$REPO_ROOT/out/releases" && zip -q -r "$ZIP" "$(basename "$STAGE_DIR")")
rm -rf "$STAGE_DIR"

echo "=== Done ==="
echo "Zip: $ZIP"
ls -lh "$ZIP"
