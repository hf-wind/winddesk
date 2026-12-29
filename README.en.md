# WindDesk

**A privacy-first real-time desktop presence solution for Windows.**

WindDesk reads available Windows media session metadata and sends only explicitly approved state to a compatible Live Desk service. Built with Rust, windows-rs, Tauri 2 and React. Maintained by [hf-wind](https://github.com/hf-wind), under the MIT license.

[简体中文](README.md)

![Synthetic interface example](docs/assets/winddesk-dark.png)

*Screenshot uses synthetic media metadata.*

## Features

- Native Windows media session metadata, with missing fields represented honestly.
- Separate local reading permission, one-time pairing and explicit public sharing.
- Windows current-user DPAPI credential protection, HTTPS and bounded responses.
- Serialized presence updates, durable sequence, heartbeats, exact retry and lease fallback.
- System tray, single instance, optional launch at sign-in, dark/light themes, Chinese/English.
- Compiled-in source and destination adapter architecture. The first adapter supports Mix Space Companion v2.

No audio recording, screen capture, window title collection, activity history or remote control. Public sharing starts off on each launch.

## Getting started

Download the Windows x64 portable application or NSIS current-user installer from [Releases](https://github.com/hf-wind/winddesk/releases) after publication. v0.1.0 is an early prerelease; binaries may be unsigned. Verify the release checksum and do not disable system security.

1. Generate a one-time code in Mix Space Admin → Integrations → Companion.
2. Enter the API base URL, device name and code in WindDesk.
3. Enable local media reading and inspect the preview.
4. Explicitly enable sharing. Your site must enable its Live Desk integration.

Disconnect removes local credentials; revoke authorization in your server admin. Companion v2 compatibility does not imply official affiliation.

## Build

Install Rust stable MSVC, C++ Build Tools/Windows SDK, Node.js, pnpm and WebView2.

```powershell
pnpm --dir apps/desktop/ui install --frozen-lockfile
pnpm --dir apps/desktop/ui build
cargo build --release --locked -p winddesk-desktop --features custom-protocol
```

Build the unsigned portable release with `.\scripts\build-release.ps1 -PortableOnly` (includes licensing and SHA-256); omit the switch to also build the NSIS installer.

See [development](docs/development/environment.md), [architecture](docs/architecture/overview.md), [security](SECURITY.md), [contribution guide](CONTRIBUTING.md) and [changelog](CHANGELOG.md).

## Limitations

Early release tested on Windows 10 x64; installer runtime acceptance, further Windows 11, ARM64 and long-running performance testing are pending. Metadata depends on the player. Artwork upload, application status, other destination adapters, a runtime third-party plugin SDK and code-signing/automatic updates are not implemented.

Thanks to [Mix Space](https://github.com/mx-space/core), [Yohaku Companion](https://github.com/Innei/YohakuCompanion), [windows-rs](https://github.com/microsoft/windows-rs) and [Tauri](https://tauri.app/).

MIT · © 2026 hf-wind and contributors.
