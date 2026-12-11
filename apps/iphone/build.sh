#!/bin/bash
set -uo pipefail
cd "$(dirname "$0")"
device=0
[[ "${1:-}" == "--device" ]] && device=1
log="$(mktemp)"
slice=()
if [[ "$device" == 1 ]]; then
  sdk=iphoneos
  lib_target=aarch64-apple-ios
  bridge_flag=--release-ios
else
  sdk=iphonesimulator
  lib_target=aarch64-apple-ios-sim
  bridge_flag=--debug-simulator
fi
if [[ ! -e "Bridge/lib/$lib_target" ]]; then
  bridge="$(mktemp -d)"
  slice=(LIBRARY_SEARCH_PATHS="$bridge/lib/$lib_target")
  ../../tools/native-bridge/build-apple.sh "$bridge" "$bridge_flag" > "$log" 2>&1 || { echo "FAIL stage=compile reason=the bridge build failed: $(grep -m1 -E '^error' "$log")"; rm -rf "$log" "$bridge"; exit 1; }
  if [[ ! -e Bridge/swift || ! -e Bridge/headers ]]; then
    mkdir -p Bridge
    cp -R "$bridge/swift" "$bridge/headers" Bridge/
  fi
fi
if [[ ! -e Bridge/editor ]]; then
  (cd ../.. && FACETS_NATIVE_EDITOR_OUT="$PWD/apps/iphone/Bridge/editor" npm run -s native-editor:build) >> "$log" 2>&1 || { echo "FAIL stage=compile reason=the native editor build failed"; rm -rf "$log" ${bridge:+"$bridge"}; exit 1; }
fi
xcodebuild build -project Facets.xcodeproj -target Facets -configuration Release -sdk "$sdk" \
  ARCHS=arm64 CODE_SIGNING_ALLOWED=NO ${slice[@]+"${slice[@]}"} 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
if [[ "$status" -ne 0 ]]; then
  echo "FAIL stage=compile reason=$(grep -m1 -E ': error: |error: ' "$log" || echo "xcodebuild exited $status")"
fi
rm -rf "$log" ${bridge:+"$bridge"}
exit "$status"
