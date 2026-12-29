# Architecture

## Scope

Independent Windows tray app, Rust + Tauri 2 + React + TypeScript. V1 first-party, compiled-in sources/destinations; optional future WASM SDK and permission boundaries. No arbitrary DLL loading, no new server requirement.

## Data flow

Source -> typed raw observation (in-memory only) -> privacy policy -> immutable sanitized snapshot -> destination-specific wire mapping -> serialized network sender. Preview uses the exact sanitized snapshot, not a duplicate implementation. Disabled source must stop capture; disabled destination must stop delivery and clear state. Fail closed.

- Sources: Windows SMTC media; optional foreground application by explicit allowlist. No window titles, path, PID, screenshot, activity history or raw audio serialization.
- Processing: unicode NFC/length normalization, per-source opt-in, per-app allowlist/alias, capability filtering and missing-data semantics.
- Destinations: Yohaku v2 built-in; future Webhook, legacy Shiro, other services via separate adapters. No fake data sent to real blog.
- Runtime: single writer per paired device, cancellation generation, persisted sequence before send, exact retry for ambiguous write, bounded backoff, lease expiry. Clear on pause, lock, sleep, quit. Fresh capture after reconnect, no historical replay. No device secrets to WebView.
- Core trait contracts and independent testing before UI. Windows DPAPI current-user protected device token. Explicit sharing and autostart switches; off by default.

## UI

Fluent-inspired desktop shell; overview + integrations + privacy + settings. Native tray. Shared typography, tokens, reusable controls, light/dark and high contrast, DPI/keyboard/reduced motion checks. Distinct preview of public state. Close settings and keep only necessary native runtime. Windows 10 no faux glass; Windows 11 system material if supported. Not the blog paper theme.

## Gates

P0 environment and actual platform/protocol probe; P1 core/tests; P2 UI prototype and design gate; P3 isolated and real preview pairing only with explicit public opt-in; P4 release, CI, signing/checksums, license review and docs. No claim of completion until verified.

## P1 checkpoint: native media and wire contract

Implemented `source-windows` WinRT source, `plugin-api` consent/normalization boundary, `sink-yohaku` capability negotiation and bounded JSON presence/clear serialization. Native source omits stale/unknown playing position, preserves real zero, derives kind and valid rate from SMTC. If playing rate is unavailable, wire uses nominal rate 1 but the native source does not fabricate progress. Source initialization is explicit; no raw identifiers/audio or credentials exposed. App names, artwork, transport, event subscriptions, pairing and protected credential storage are not implemented yet. No network mutation is possible from the current Rust codec.

Conference of fixture checks: Rust-generated active, idle, clear accepted by actual local Core schema, no server writes. Independent transport/lifecycle verification remains required.

## Review implementation

The runtime in crates/core serializes source, consent, pairing and network mutations, persists a sequence before each write, performs at most one exact retry for ambiguous transport failures and uses backoff/lease fallback. A newer disable intent closes the gate synchronously before queuing clear; stale enables cannot reopen it. Native source watches Windows SMTC events, with bounded fallback sampling. A separate media preview switch starts capture; sharing requires another explicit switch and compatible paired server. Windows account-local DPAPI stores the device credential record, not the renderer. The tray shell uses a Windows WTS/power callback and single-instance protection, with a fail-closed sharing gate if system notification registration fails; suspend clears and stops capture, resume never re-enables public sharing.

The built Tauri desktop uses only local assets. Close hides the WebView and preserves the tray; no sharing is auto-enabled on restart. This is a deliberate review-stage tradeoff to retain the system hook while hidden. Release-stage measurement may justify moving event notification ownership to a dedicated native window and releasing the hidden WebView.
