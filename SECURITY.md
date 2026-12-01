# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in the Facets client, please report it
privately to **contact@getfacets.app** instead of opening a public issue or
posting details publicly.

Please include:

- A clear description of the vulnerability and which threat model promise in
  `THREAT_MODEL.md` it violates.
- Affected files, components, or protocol flows.
- Reproduction steps or a minimal proof of concept.
- Your assessment of the impact.

## What to Expect

- We will acknowledge receipt of your report promptly.
- We will investigate, validate the impact against `THREAT_MODEL.md`, and keep
  you updated as we prepare a fix.
- Please allow reasonable time to investigate and ship a fix to users before
  any public disclosure.

## Scope

- Security issues in the Mac and iPhone client source code published in this
  repository, as defined in `THREAT_MODEL.md`.
- Do not test against other users' accounts, spaces, or data, and do not run
  automated denial-of-service or volumetric attacks against production
  infrastructure.
