# Facets Client Source (v0.1.4)

This repository contains the source-available client code for **Facets**
(macOS and iPhone) published for security review and inspection.

## Layout

- `apps/desktop`: macOS desktop shell (Tauri Rust host, native Secure Enclave unlock key, and native recovery phrase helper).
- `apps/web`: Desktop application UI and document editor frontend.
- `apps/iphone`: Native SwiftUI iPhone app and notification service extension.
- `packages`: Shared client contracts and UI design system.
- `crates`: Client Rust core: cryptography (OpenMLS, AES-GCM, Argon2id, vault wrap), SQLCipher encrypted store, sync engine, runtime authority, and native bridge.

## Security & Licensing

- `THREAT_MODEL.md`: Security guarantees, trust boundaries, and explicit
  in-scope / out-of-scope assumptions.
- `SECURITY.md`: Responsible disclosure instructions (`contact@getfacets.app`).
- `LICENSE`: All rights reserved — source-available for inspection only.

## Intentionally Omitted

- Server / relay infrastructure and deployment configuration.
- Test suites, harnesses, fixtures, and internal development tooling.
- Bundled ML runtime/model binaries and code-signing provisioning profiles.
- Internal planning documents and commit history.
