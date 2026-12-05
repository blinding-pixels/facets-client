#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")"
log="$(mktemp)"
xcodebuild build -project Facets.xcodeproj -target Facets -configuration Release -sdk iphonesimulator \
  ARCHS=arm64 CODE_SIGNING_ALLOWED=NO 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [[ "$status" -ne 0 ]]; then
  echo "FAIL stage=compile reason=$(grep -m1 -E ': error: |error: ' "$log" || echo "xcodebuild exited $status")"
fi
rm -f "$log"
exit "$status"
