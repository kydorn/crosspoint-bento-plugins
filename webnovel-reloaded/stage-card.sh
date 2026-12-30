#!/bin/sh
# Add the browser surface and event manifest to the dsn build output so the
# staged card folder is the complete two-surface plugin. Run after `dsn build`.
set -eu
cd "$(dirname "$0")"
app=webnovel-reloaded
out="build/plugin/$app"
[ -f "$out/manifest.json" ] || { echo "stage-card.sh: run dsn build first" >&2; exit 1; }
cp device.json "$out/device.json"
cp plugin.js "$out/plugin.js"
cp README.md "$out/README.md"
jq -s '.[0] * .[1]' "$out/manifest.json" web-manifest.json > "$out/manifest.json.tmp"
mv "$out/manifest.json.tmp" "$out/manifest.json"
echo "staged $out: $(ls "$out" | tr '\n' ' ')"
