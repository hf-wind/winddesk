# WindDesk (working name)

A privacy-first Windows presence client. First target: Yohaku Live Desk (Companion v2). This is an independent project, not an official Yohaku client. The working name is provisional.

**Status:** P0 environment and probes verified; P1 native source, privacy normalization and Companion v2 codec implemented and tested. Full authenticated protocol lifecycle, application UI and real player compatibility are pending. No active sharing, public release or production pairing yet.

## Development

See [environment setup](docs/development/environment.md), [architecture](docs/architecture/overview.md), [protocol research](docs/architecture/yohaku-v2.md) and [verification](docs/testing/p0.md).

## P0 probes

- `node --test scripts/probe-capabilities.test.mjs` — no credentials, no network writes.
- `node scripts/probe-capabilities.mjs <API base URL>` — read-only capabilities, HTTPS except loopback.
- `scripts/probe-winrt.ps1` via Windows PowerShell 5.1 — native manager, only booleans for metadata availability.
- `scripts/verify.ps1` after Rust dependencies are resolved and Cargo.lock exists — fmt, clippy, tests, media probe.
- `scripts/check-wire-contract.ts <path-to-existing-Core-companion.schema.ts>` — optional local upstream schema check using that checkout's tsx and tsconfig, no database or mutation.
