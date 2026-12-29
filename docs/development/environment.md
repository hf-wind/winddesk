# Windows development environment

Requirements: Windows x64, Rust stable MSVC, rustfmt and Clippy, MSVC C++ Build Tools, Windows SDK, Node.js, pnpm (matches UI packageManager) and WebView2. See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

For normal Rustup installations, use the shell's existing Cargo. Developers using an isolated Rustup/Cargo root may set `WINDDESK_TOOL_ROOT` to a directory containing `rustup/` and `cargo/bin/`, then dot-source `scripts/dev-env.ps1`. This never changes persistent PATH.

Verified development environment for the first build: Rust/Cargo 1.101.0 x86_64-pc-windows-msvc, MSVC 14.44.35207, Windows SDK 10.0.26100, Node 26.15.1, pnpm 12.14.0 and Windows 10 22H2 x64. Native Rust and MSVC compile/link/run smoke checks passed. Other configurations should run the verification script.

Build locally:
```powershell
. .\scripts\dev-env.ps1
pnpm --dir apps/desktop/ui install --frozen-lockfile
pnpm --dir apps/desktop/ui build
cargo build --release --locked -p winddesk-desktop --features custom-protocol
```

Run `scripts/verify.ps1` for the full workspace check; the local upstream schema compatibility probe can additionally validate against an authorized Mix Space checkout. Never include real server credentials or media metadata in tests.
