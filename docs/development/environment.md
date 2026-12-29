# Windows development environment

User-selected folders: D:\\tool for tools and D:\\project for the independent project. Rustup state: `D:\\tool\\winddesk-dev\\rustup`; Cargo binaries and cache: `D:\\tool\\winddesk-dev\\cargo`. Visual Studio Build Tools: `D:\\tool\\winddesk-dev\\vs-buildtools`; cache/shared components under the same tools directory where supported. Microsoft installer and SDK may place required system components on C: by design.

Existing Node 26.15.1 / pnpm 12.14.0 / Git 2.56.1 / WebView2. Windows 10 22H2 x64. Install only missing Rust stable MSVC toolchain, rustfmt, clippy, MSVC x64/x86 and Windows SDK. No full Visual Studio IDE needed. Do not alter globally installed Node/pnpm and do not overwrite existing environment variables.

Use `scripts/dev-env.ps1` (dot source) to configure this shell before Cargo. No credentials or site addresses belong here. Toolchain verification pending successful installation.

## Installation observation

Microsoft Build Tools installer exited successfully (0). Installed MSVC 14.44.35207 under D:\tool\winddesk-dev\vs-buildtools, SDK 10.0.26100.0 in the system Windows Kits location. Rust installer checksum verified against official SHA-256. Rust stable download is not yet marked complete.

MSVC version banner Visual Studio 2022 Developer Command Prompt 17.14.47; native smoke compiled through vcvars64.bat. The developer shell script isolates Cargo/Rustup environment from existing Node setup. No global PATH changes made. SDK automatically installed in Microsoft system location.

## Verified final environment

Rust stable x86_64-pc-windows-msvc 1.101.0, Cargo 1.101.0, rustfmt 1.12.0-stable, Clippy 0.1.101, MSVC 14.44.35207, Windows SDK 10.0.26100.0, Node 26.15.1, pnpm 12.14.0. Original rustc package downloader stalled; recovered from the same official source using HTTP ranges, verified exact SHA-256 53cc02e86e43f2c41a73a12f4e585ba17421cb3dab492c88cf92152d0a74ac6e, then installed the minimal toolchain from verified cache. No global Rust or proxy setting changed. Native Rust compiler/linker smoke succeeded. Cargo.lock resolves 15 dependencies for the P0 platform probe. Native verification passes.
