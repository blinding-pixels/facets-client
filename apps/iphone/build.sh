#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")"
log="$(mktemp)"
slice=()
if [[ ! -e Bridge/lib/aarch64-apple-ios-sim ]]; then
  # run-journey.sh deletes Bridge/lib once its test bundle is built (1.5 GB); link a copy of the slice that goes when this build ends.
  bridge="$(mktemp -d)"
  slice=(LIBRARY_SEARCH_PATHS="$bridge/lib/aarch64-apple-ios-sim")
  ../../tools/native-bridge/build-apple.sh "$bridge" --debug-simulator > "$log" 2>&1 || { echo "FAIL stage=compile reason=the bridge build failed: $(grep -m1 -E '^error' "$log")"; rm -rf "$log" "$bridge"; exit 1; }
fi
xcodebuild build -project Facets.xcodeproj -target Facets -configuration Release -sdk iphonesimulator \
  ARCHS=arm64 CODE_SIGNING_ALLOWED=NO ${slice[@]+"${slice[@]}"} 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [[ "$status" -ne 0 ]]; then
  echo "FAIL stage=compile reason=$(grep -m1 -E ': error: |error: ' "$log" || echo "xcodebuild exited $status")"
fi
rm -rf "$log" ${bridge:+"$bridge"}
exit "$status"
