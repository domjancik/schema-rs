#!/usr/bin/env bash
set -euo pipefail
case "$PLATFORM" in
  windows-x64) suffix=.exe ;;
  linux-x64|macos-arm64) suffix='' ;;
  *) echo 'Unsupported platform' >&2; exit 1 ;;
esac
mkdir dist
mkdir Schema-Studio
bin="Schema-Studio/Schema-Studio$suffix"
cp "${CARGO_TARGET_DIR:-../../target}/studio-release/atelier$suffix" "$bin"
chmod +x "$bin"
cp README.md assets/*-license.txt Schema-Studio/
printf 'Open the Temple workspace with ./%s --workspace=temple\nOpen the Builder layout with ./%s --workspace=build\nRun the offline package check with ./%s --check-workspace\n' \
  "Schema-Studio$suffix" "Schema-Studio$suffix" "Schema-Studio$suffix" > Schema-Studio/START.txt
printf 'Schéma Studio %s\nCommit %s\nPlatform %s\nEngine %s\n' "$GITHUB_REF_NAME" "$GITHUB_SHA" "$PLATFORM" \
  "$GITHUB_SHA" > Schema-Studio/BUILD.txt
if [[ "$PLATFORM" == macos-arm64 ]]; then
  codesign --force --sign - "$bin"
  codesign --verify "$bin"
fi
# Run from an empty directory so a local save can never enter the archive.
mkdir smoke
tick=$(cd smoke && "../$bin" --headless | tr -d '\r' | tail -n 1)
echo "Last engine tick: $tick"
[[ "$tick" =~ ^[1-9][0-9]*$ ]]
if [[ "$PLATFORM" == windows-x64 ]]; then
  # Explicitly use Windows bsdtar. Git Bash may put GNU tar first on PATH.
  "$SYSTEMROOT/System32/tar.exe" -a -cf dist/Schema-Studio-windows-x64.zip Schema-Studio
else
  tar -czf "dist/Schema-Studio-$PLATFORM.tar.gz" Schema-Studio
fi
