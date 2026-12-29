# WindDesk UI design contract
## Intent
A Windows-native, device-local client, not a website dashboard. Users should first understand **what is shared**, not manage data tables. The first screen uses a neutral sidebar, low-noise surfaces, concise media preview and two independent permission switches. A restrained sea-green accent is used only for active states and primary intent; no fake glass or decorative overlay. The album-art tile is an abstract record icon when cover artwork is unavailable, never fabricated cover art.

## Shared system
- Windows typography follows Segoe UI Variable / Segoe UI / Microsoft YaHei UI. Body 14px, page title 31px, section 16px; secondary labels and metadata quieter, no fixed manual color in components.
- Shared CSS design tokens in src/styles.css define canvas, surface, border, text, accent, status, radii and spacing. Use Row, Section, Toggle, Badge, Icon; do not improvise new control geometry.
- Native window chrome belongs to Tauri. Renderer doesn't attempt fake title-bar or system controls.
- Supported layouts: 920×620 initial, scrollable at smaller dimensions. No fixed viewport height cards, no overflow on long API URL or music metadata. Compact sidebar at narrow size; no separate mobile dashboard.
- System / light / dark preferences are local-only. Reduced motion and forced-colors supported; semantic switches, keyboard focus and usable contrast. Only language/theme preferences use localStorage; endpoint, one-time code, pairing credentials, media history must never be persisted in renderer.
- UI has no invented runtime data. Tauri command results supply state. Initial disconnected/error states remain honest; synthetic fixtures are tests only. Older response revisions cannot override newer state events. Events drive refresh; focus/visibility do a bounded read, no polling loop.
- Consent: media reading default off; public sharing separate, requires a paired device; pairing explicitly says it does not enable sharing. Unknown duration and position display placeholders, no animation pretending to have progress. Disconnect has a confirmation.
- Required tests are typecheck, UI build, component/contract tests and desktop visual review in light/dark. Future UI changes must update this contract rather than inventing arbitrary styling.


## Credential recovery and verification
If the native runtime reports storageFault, the Integrations page blocks pairing and exposes a confirmed local-record recovery action via disconnect_device. It never implies that a corrupted credential is connected. The user can only pair again after recovery succeeds.

The component suite covers opt-in, empty/unknown media timing, safe endpoint validation, exact pair IPC, no automatic sharing, confirmation and credential recovery, revision ordering and non-secret theme/language preferences. Verified 13 tests, TypeScript and production build. Visual review used isolated synthetic fixtures at 920 × 620 with light/unpaired and dark/paired states, never real media or a public endpoint. Vite 7.3.8, Vitest 4.1.12 and jsdom 31.3.0 (parse5 8.1.1) are pinned to remediate findings in earlier dev tooling versions; audit findings were all dev-only. The updated dependency tree was checked; no second full remote audit performed.
