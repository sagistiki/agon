#!/bin/bash
# Builds a clean public macOS release of Agon and publishes it to GitHub Releases.
# Uploads both a versioned archive (Agon-<version>-macos-arm64.zip) and a stable
# alias (Agon-macos-arm64.zip) so the "latest build" download link always points
# to the newest release automatically.
#
# Usage:
#     ./release.sh              # uses version from Cargo.toml (e.g. v0.1.0)
#     ./release.sh v0.2.0       # publishes tag v0.2.0

set -euo pipefail
cd "$(dirname "$0")"

VERSION="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
TAG="${1:-v$VERSION}"
ARCH="$(uname -m)"

PUBLIC=1 ZIP=1 ./package_app.sh "$PWD/dist"

VERSIONED_ZIP="dist/Agon-${VERSION}-macos-${ARCH}.zip"
LATEST_ZIP="dist/Agon-macos-${ARCH}.zip"

if gh release view "$TAG" >/dev/null 2>&1; then
    echo "Updating existing release $TAG..."
    gh release upload "$TAG" "$VERSIONED_ZIP" "$LATEST_ZIP" --clobber
else
    echo "Creating release $TAG..."
    gh release create "$TAG" "$VERSIONED_ZIP" "$LATEST_ZIP" \
        --title "Agon $VERSION" \
        --generate-notes
fi

REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
echo ""
echo "Published $TAG:"
echo "  Release page:    https://github.com/${REPO}/releases/tag/${TAG}"
echo "  Always latest:   https://github.com/${REPO}/releases/latest"
echo "  Direct download: https://github.com/${REPO}/releases/latest/download/Agon-macos-${ARCH}.zip"
