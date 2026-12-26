#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REMOTE_URL="$(git -C "$ROOT" remote get-url origin)"

"$ROOT/scripts/build_web.sh" "$ROOT/dist"

TMP_REPO="$(mktemp -d)"
trap 'rm -rf "$TMP_REPO"' EXIT

cp -a "$ROOT/dist/." "$TMP_REPO/"
cd "$TMP_REPO"
git init -b gh-pages
git add -A
git commit -m "Deploy Isaac Save Viewer WASM to GitHub Pages"
git push --force "$REMOTE_URL" gh-pages:gh-pages

echo "Deployed to gh-pages on $REMOTE_URL"
