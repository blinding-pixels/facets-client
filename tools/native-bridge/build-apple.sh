#!/bin/bash
set -euo pipefail
repository="$(cd "$(dirname "$0")/../.." && pwd)"
output="${1:-$repository/target/native-bridge}"
work="${CARGO_TARGET_DIR:-$repository/target}"
library=libfacets_native_bridge.a
export FACETS_CLERK_FRONTEND_API_URL="$(cat "$repository/infra/facets-prod/clerk-frontend-api-url.txt")"
export FACETS_OBJECT_STORE_EDGE_BASE_URL="${FACETS_OBJECT_STORE_EDGE_BASE_URL:-https://files.getfacets.app}"
[[ -n "${2:-}" ]] || node "$repository/scripts/smoke-production.mjs"
rm -rf "$output"
mkdir -p "$output/headers"
cd "$repository"

slice() {
  mkdir -p "$output/lib/$1"
  cp "$2" "$output/lib/$1/$library"
}

profile=release
targets=(aarch64-apple-ios aarch64-apple-ios-sim)
mode="${2:-}"
[[ "$mode" == "--debug-simulator" ]] && profile=debug && targets=(aarch64-apple-ios-sim)
[[ "$mode" == "--release-ios" ]] && profile=release && targets=(aarch64-apple-ios)
release=()
[[ "$profile" == release ]] && release=(--release)
cargo build ${release[@]+"${release[@]}"} --locked -p facets-native-bridge --features bindgen --bin uniffi-bindgen
cargo rustc ${release[@]+"${release[@]}"} --locked -p facets-native-bridge --features bindgen --lib --crate-type staticlib
[[ "$profile" == release && "$mode" != "--release-ios" ]] && slice macos "$work/$profile/$library"
"$work/$profile/uniffi-bindgen" generate --library "$work/$profile/$library" --language swift --out-dir "$output/swift"
[[ "$profile" == release && "$mode" != "--release-ios" ]] && "$work/release/uniffi-bindgen" generate --library "$work/$profile/$library" --language kotlin --out-dir "$output/kotlin" --no-format
for target in "${targets[@]}"; do
  ORT_LIB_LOCATION="$repository/crates/facets-capture-parser/onnxruntime/$target" \
    cargo rustc ${release[@]+"${release[@]}"} --locked -p facets-native-bridge --lib --crate-type staticlib --target "$target"
  slice "$target" "$work/$target/$profile/$library"
  [[ "$profile" == release ]] && rm -rf "$work/$target/release/deps" "$work/$target/release/build"
done
cp "$repository/apps/desktop/native/macos/platform-unlock-key/FacetsPlatformUnlockKey.swift" "$repository/tools/native-bridge/swift/SecureEnclavePlatformUnlockKey.swift" "$output/swift/"
cp "$output"/swift/*FFI.h "$output/headers/"
cat "$output"/swift/*FFI.modulemap > "$output/headers/module.modulemap"
[[ "$profile" == debug || "$mode" == "--release-ios" ]] && exit 0
xcodebuild -create-xcframework \
  -library "$output/lib/aarch64-apple-ios/$library" -headers "$output/headers" \
  -library "$output/lib/aarch64-apple-ios-sim/$library" -headers "$output/headers" \
  -library "$output/lib/macos/$library" -headers "$output/headers" \
  -output "$output/FacetsNativeBridge.xcframework"

[[ "${2:-}" == "--probe" ]] || exit 0
probe() {
  xcrun swiftc -O -module-name FacetsProbe -I "$output/headers" -Xcc -fmodule-map-file="$output/headers/module.modulemap" \
    "$output"/swift/*.swift "$repository/tools/native-bridge/probe/main.swift" "$output/lib/$1/$library" \
    -framework Security -framework SystemConfiguration -framework LocalAuthentication -framework CryptoKit -framework CoreML -lc++ "${@:2}"
}
probe macos -o "$output/probe-macos"
"$output/probe-macos" "$(mktemp -d)/FacetsNativeProbe"
simulator="${PROBE_SIMULATOR:?set PROBE_SIMULATOR to a simulator device id}"
app="$output/FacetsProbe.app"
mkdir -p "$app"
cp "$repository/tools/native-bridge/probe/Info.plist" "$app/Info.plist"
probe aarch64-apple-ios-sim -target arm64-apple-ios17.0-simulator -sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)" \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __entitlements -Xlinker "$repository/tools/native-bridge/probe/simulator.entitlements" \
  "$repository/tools/native-bridge/probe/SimulatorStandInUnlockKey.swift" -o "$app/FacetsProbe"
codesign -f -s - "$app"
xcrun simctl boot "$simulator" 2>/dev/null || true
xcrun simctl bootstatus "$simulator" -b >/dev/null
xcrun simctl uninstall "$simulator" app.facets.nativeprobe || true
xcrun simctl install "$simulator" "$app"
xcrun simctl spawn "$simulator" notifyutil -s com.apple.BiometricKit.enrollmentChanged 1
xcrun simctl spawn "$simulator" notifyutil -p com.apple.BiometricKit.enrollmentChanged
data="$(xcrun simctl get_app_container "$simulator" app.facets.nativeprobe data)"
store="$data/Library/Application Support/FacetsNativeProbe"
for open in first second; do
  echo "open $open"
  ( while true; do sleep 2; xcrun simctl spawn "$simulator" notifyutil -p com.apple.BiometricKit_Sim.pearl.match; done ) &
  matcher=$!
  xcrun simctl launch --console-pty --terminate-running-process "$simulator" app.facets.nativeprobe "$store"
  kill "$matcher"
  cat "$data/Library/Application Support/probe-transcript.txt"
done
