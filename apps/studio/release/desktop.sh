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
if [[ -n "${SCHEMA_CAPTURE_REVISION:-}" ]]; then
  [[ "$SCHEMA_CAPTURE_REVISION" == "$GITHUB_SHA" ]]
  version=$("./$bin" --version | tr -d '\r')
  [[ "$version" == "Schema Studio "*' capture-preview '"$GITHUB_SHA" ]]
  for mode in temple build; do
    if [[ "$mode" == temple ]]; then title=Temple; else title=Builder; fi
    case "$PLATFORM" in
      windows-x64)
        printf '@echo off\r\n"%%~dp0Schema-Studio.exe" --workspace=%s\r\n' "$mode" > "Schema-Studio/Open $title.cmd"
        ;;
      *)
        if [[ "$PLATFORM" == macos-arm64 ]]; then ext=command; else ext=sh; fi
        launcher="Schema-Studio/Open $title.$ext"
        printf '#!/bin/sh\nexec "$(dirname "$0")/Schema-Studio" --workspace=%s\n' "$mode" > "$launcher"
        chmod +x "$launcher"
        ;;
    esac
  done
  cat >> Schema-Studio/START.txt <<'EOF'

This desktop preview cannot send local lighting output.
Extract the full folder somewhere writable. Open Temple starts the example.
Open Builder starts a new layout. Run Schema-Studio for standard Studio.
Use W, E or R for Move, Rotate or Scale. Drag an object directly to move it.
Use Projects to save a portable file. Keep the saves folder when upgrading.
EOF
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
