# WindDesk (working name)

A privacy-first Windows presence client, built in Rust and Tauri. First target: Yohaku Live Desk / Mix Space Companion v2. Independent, unofficial project. **Review build**, not an official public release.

## Quick start (Windows)

Double-click `WindDesk.cmd` at the repository root, or open `artifacts/review-final/WindDesk.exe` directly. If an older review instance is in the tray, use its Exit menu before launching the refreshed build. The window can be closed to the tray; Exit clears sharing best-effort and stops the process.

A fresh installation starts **unpaired**; local media reading and public sharing are disabled on every launch, no automatic startup unless explicitly enabled. Previously paired devices retain only their protected credentials. Local media preview needs user opt-in. A paired device is not automatically shared. No captured audio, window titles, screen, or process paths are sent.

1. Open Mix Space Admin > Integrations > Companion and generate a one-time pairing code.
2. Open WindDesk > Integrations. Enter the Mix Space API base URL including its API prefix, if any (local development: `http://127.0.0.1:2334`), a device name and the new code.
3. Enable local media reading and review the actual approved fields. Missing media position/duration/album remain unavailable.
4. Enable public sharing only when ready. Live Desk must be enabled in your Yohaku theme configuration.
5. Pause sharing or disconnect to clear public state best-effort. To revoke a device's server authorization, remove it in Mix Space Admin.

## Development

See [environment setup](docs/development/environment.md), [architecture](docs/architecture/overview.md), [protocol research](docs/architecture/yohaku-v2.md), [credential storage](docs/architecture/credential-store.md), [UI design](docs/design/ui.md) and [review verification](docs/testing/review-build.md).

In a PowerShell shell:
- `. .\scripts\dev-env.ps1` sets the isolated D-drive Rust / Cargo environment for this shell.
- `.\scripts\verify.ps1` runs formatting, Clippy, Rust tests, read-only probes, frontend tests and production frontend build.
- `.\scripts\build-review.ps1` builds the local Tauri review executable with embedded frontend and SHA-256.

This build includes the media source, explicit privacy pipeline, HTTPS pairing and Companion v2 mutations, Windows DPAPI storage, tray and native window, optional autostart and serialized worker with persistent sequence and lease fallback. Player-specific enrichment, album art transfer, additional destinations and runtime third-party plugins are out of scope for the first review. Source and destination crates form the compiled extension boundary.

## Status and limits

Actual local media source and real Core capabilities verified; authenticated HTTP lifecycle validated using an isolated local fixture. Actual end-to-end pairing with your site's owner account requires a new owner-generated code. No existing site state changed. OS lock / sleep hook is wired; runtime suspend/resume behavior tested with a simulated system event, actual OS session power cycle and long-haul memory / battery measurement remain for release acceptance. No installer, public release or code signing is claimed by this review version.
