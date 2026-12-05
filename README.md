# Facets Client Source (v0.1.5)

This repository contains the source-available client code for **Facets**
(macOS and iPhone) published for security review and inspection.

## Layout

- `apps/desktop`: macOS desktop shell (Tauri Rust host, native Secure Enclave unlock key, and native recovery phrase helper).
- `apps/web`: Desktop application UI and document editor frontend.
- `apps/iphone`: Native SwiftUI iPhone app and notification service extension.
- `packages`: Shared client contracts and UI design system.
- `crates`: Client Rust core: cryptography (OpenMLS, AES-GCM, Argon2id, vault wrap), SQLCipher encrypted store, sync engine, runtime authority, and native bridge.
- `proverif`: ProVerif models of the client's security protocols, each query's expected result and negative controls (`proverif/models.json`), and a runner (`proverif/run.mjs`).
- `tools/native-bridge`: Swift Secure Enclave bridge adapter and the script that builds the iPhone native bridge.

Build inputs at the top level: `Cargo.toml` and `Cargo.lock` (Rust
workspace, locked dependency versions), `rust-toolchain.toml`,
`package.json` and `package-lock.json` (web and editor builds),
`scripts/tanstack-vendor-aliases.json`, `THIRD_PARTY_NOTICES.md` and
`infra/facets-prod/clerk-frontend-api-url.txt` (the public Clerk origin the
identity crate compiles in).

## Requirements

- A Mac with Apple silicon and Xcode (the Mac app compiles Swift helpers with
  `swiftc`; the iPhone app builds with `xcodebuild`).
- Rust 1.99.1 (pinned in `rust-toolchain.toml`) with the
  `aarch64-apple-ios-sim` target for the iPhone app.
- Node.js >=22.6.0 and npm.
- `xz` to unpack the ONNX Runtime archives.

## Setup

Install the npm dependencies, then fetch TanStack Query 5.101.2, which
the private repository vendors unchanged from npm:

```sh
npm ci
mkdir -p vendor/tanstack-query/react-query
curl -fsSL -o /tmp/react-query.tgz https://registry.npmjs.org/@tanstack/react-query/-/react-query-5.101.2.tgz
echo "4ff1a83623af849e85905c60dc2cb151d12b84919ee76a92ec73eba408ea26d9  /tmp/react-query.tgz" | shasum -a 256 -c
tar -xzf /tmp/react-query.tgz --strip-components=1 -C vendor/tanstack-query/react-query
mkdir -p vendor/tanstack-query/query-core
curl -fsSL -o /tmp/query-core.tgz https://registry.npmjs.org/@tanstack/query-core/-/query-core-5.101.2.tgz
echo "2b09e33e8e2740fbba5bf3356addf5379279f98e710e3751e58da7431ce1fb60  /tmp/query-core.tgz" | shasum -a 256 -c
tar -xzf /tmp/query-core.tgz --strip-components=1 -C vendor/tanstack-query/query-core
```

Check the Rust workspace, apart from the Mac app crate (which needs the assets
below):

```sh
cargo check --workspace --exclude facets-desktop --locked
```

Build the desktop UI and the iPhone document editor page:

```sh
npm run build:web
npm run native-editor:build
```

## Build the Mac app

1. Generate the app icons from the published SVG:
   `npx tauri icon apps/desktop/src-tauri/icons/app-icon.svg -o apps/desktop/src-tauri/icons`
2. Provide the two fonts the app bundles, `packages/ui/fonts/manrope-latin.woff2`
   and `packages/ui/fonts/newsreader-normal-latin.woff2` (Manrope and
   Newsreader, SIL Open Font License 1.1). The font files are not published.
   Empty files let the build finish; the app then uses system fonts.
3. Create `apps/desktop/src-tauri/resources/capture-parser/`. The on-device
   capture parser models are not published; with the folder empty the app
   builds, and capture parsing has no model to run.
4. Fetch ONNX Runtime 1.24.2, the static build the `ort` crate pins:

   ```sh
   mkdir -p crates/facets-capture-parser/onnxruntime/aarch64-apple-darwin
   curl -fsSL -o /tmp/ort-aarch64-apple-darwin.tar.lzma2 "https://cdn.pyke.io/0/pyke:ort-rs/ms@1.24.2/aarch64-apple-darwin.tar.lzma2"
   echo "612739f75438dc0a075461e1fb454226b4a1eb175e60a7271ba966bbbb972cd4  /tmp/ort-aarch64-apple-darwin.tar.lzma2" | shasum -a 256 -c
   xz -dc --format=raw --lzma2=dict=128MiB /tmp/ort-aarch64-apple-darwin.tar.lzma2 | tar -x -C crates/facets-capture-parser/onnxruntime/aarch64-apple-darwin
   echo "4d53c916ea95f09203324f9aad7b76f75c16d8a4bc98f8a949ea0ac73c07604d  crates/facets-capture-parser/onnxruntime/aarch64-apple-darwin/libonnxruntime.a" | shasum -a 256 -c
   ```

5. Check and build. The build is unsigned (ad-hoc), has no provisioning profile
   and creates no updater artifacts:

   ```sh
   cargo check --workspace --locked
   export ORT_LIB_LOCATION="$PWD/crates/facets-capture-parser/onnxruntime/aarch64-apple-darwin"
   export FACETS_CLERK_FRONTEND_API_URL="$(cat infra/facets-prod/clerk-frontend-api-url.txt)"
   npx tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false,"macOS":{"signingIdentity":"-","files":{"embedded.provisionprofile":null}}}}'
   ```

   The app is written to `target/release/bundle/macos/Facets.app`.

## Build the iPhone app (simulator)

After the Mac steps 2 and 3, fetch the simulator ONNX Runtime, build the native
bridge, the editor page, and the app:

```sh
mkdir -p crates/facets-capture-parser/onnxruntime/aarch64-apple-ios-sim
curl -fsSL -o /tmp/ort-aarch64-apple-ios-sim.tar.lzma2 "https://cdn.pyke.io/0/pyke:ort-rs/ms@1.24.2/aarch64-apple-ios-sim.tar.lzma2"
echo "73ef2f89087d72aaccf4228bcfe0225f63ccc137048fe584f4e024f41b725b79  /tmp/ort-aarch64-apple-ios-sim.tar.lzma2" | shasum -a 256 -c
xz -dc --format=raw --lzma2=dict=128MiB /tmp/ort-aarch64-apple-ios-sim.tar.lzma2 | tar -x -C crates/facets-capture-parser/onnxruntime/aarch64-apple-ios-sim
echo "6adfedc5a4f5d2f7ee318c2b879bc30bd39d96ea16b30c8a64ab475f5e5ffa51  crates/facets-capture-parser/onnxruntime/aarch64-apple-ios-sim/libonnxruntime.a" | shasum -a 256 -c
tools/native-bridge/build-apple.sh "$PWD/apps/iphone/Bridge" --debug-simulator
npm run native-editor:build
apps/iphone/build.sh
```

`apps/iphone/build.sh` builds for the simulator with code signing off. The app
icon image (`apps/iphone/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png`)
is not published; generate it from `apps/desktop/src-tauri/icons/app-icon.svg`
if you want one. A device build needs the developer's signing team and
provisioning, which are not published.

## ProVerif models

`proverif/` holds the ProVerif models of the client's security protocols.
`proverif/models.json` lists every model, the expected result of each query
in file order (`true`, `false`, or `attack`), and its negative controls:
edits that remove one check from the model, each with the results expected
once that check is gone.

The models need ProVerif 2.05 exactly. Install it with:

```sh
brew install opam && opam init -y --bare -n && opam switch create proverif-2.05 ocaml-base-compiler.4.14.2 -y && opam install -y --switch proverif-2.05 ocamlfind && d=$(mktemp -d) && curl -fsSL -o "$d/pv.tgz" https://proverif.inria.fr/proverif2.05.tar.gz && echo "4871f53c32ab4a04669a060c4886ba5d9080496963fb980a9a62d2c429ceabc4  $d/pv.tgz" | shasum -a 256 -c && tar -xzf "$d/pv.tgz" -C "$d" && (cd "$d/proverif2.05" && opam exec --switch proverif-2.05 -- ./build -nointeract) && cp "$d/proverif2.05/proverif" "$(opam var --switch proverif-2.05 bin)/"
```

Then run every model and control (Node.js >=22.6.0):

```sh
FACETS_PROVERIF="$HOME/.opam/proverif-2.05/bin/proverif" node proverif/run.mjs proverif/models.json
```

Each case prints `ok` or `FAIL` with the expected and actual results;
`--filter <regex>` runs a subset. The command exits non-zero on any mismatch.

## Security & Licensing

- `THREAT_MODEL.md`: Security guarantees, trust boundaries, and explicit
  in-scope / out-of-scope assumptions.
- `SECURITY.md`: Responsible disclosure instructions (`contact@getfacets.app`).
- For the license, refer to `LICENSE`.

## Intentionally Omitted

- Server / relay infrastructure and deployment configuration.
- Test suites, harnesses, fixtures, and internal development tooling.
- Bundled ML runtime/model binaries (ONNX Runtime archives and the capture
  parser models), fonts, app icon images, and other binary files.
- Code-signing identities, provisioning profiles, and the updater signing key.
- Internal planning documents and commit history.
