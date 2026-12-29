# Desktop review acceptance record

Date: 2026-12-29 (local time)

- Actual user's Windows SMTC probe: one current media session; title and artist available, album/duration/position unavailable. No raw audio, song names, or platform identifiers logged or transmitted.
- Full workspace formatting and Clippy -D warnings passed. Rust 31 tests passed (5 core lifecycle, 5 DPAPI, 6 privacy, 11 wire and transport, 4 source). JS read-only capabilities 8 passed. React TypeScript and Vite production build, 13 UI tests passed.
- Actual Core schema checks: 17 synthetic contract and 3 Rust-produced bodies. Real Rust GET to local preview capability API passed: v2, media timeline, artwork supported, heartbeat 30 s, lease 30–120 s; no real mutation.
- Isolated real-loopback HTTP lifecycle covers pairing without publication, DPAPI encrypted record/restart, exact same-body repeat after ambiguous dropped response, sequence advancement, pause/clear, heartbeat, stale-enable cancellation, suspend/resume, credential corruption recovery. Windows test fixture accepted sockets inherited a nonblocking listener intermittently; fixed explicit blocking mode and 30 consecutive parallel runs of the complete five core tests passed.
- UI screenshot review with fixtures at 920x620 dark/light. Actual embedded Tauri application compiled and launched on Windows, visible native window verified; closing hid the window while the process remained running. Root process working set approximately 40 MB observed while tray-hidden, not a comprehensive WebView process-group measurement.
- Security: real public sharing disabled by default; no actual site pairing or write was performed during review. WebView uses local bundled HTML/CSS/JS, narrow IPC commands, no credentials in UI. No autostart setting was changed during review.
- Pending release acceptance: owner-generated real site pairing and user-reviewed public sharing; actual OS lock/sleep cycle and restart test, Windows 11/DPI matrix, long-haul/performance/battery measurement, actual signed installer/update and complete dependency/license release audit. Not a public production release.
