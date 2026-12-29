# WindDesk engineering rules

- This project is independent of Maple Memories. Do not write to the blog checkout or use production secrets.
- Check Git status and keep changes scoped. Do not publish, push or enable public sharing without explicit user approval.
- P0 first: toolchain, platform API, protocol contract and isolated integration. Do not report validation that has not run.
- No silent auto-start, window-title capture, remote control, raw audio, activity history or privileged services. No secrets in logs, tests, frontend or Git.
- Keep source providers, privacy policy, typed core state and destinations separate. Destinations consume only sanitized snapshots. Third-party dynamic plugins are out of scope for v1.
- Update design and test documentation for behavior/UI changes. Use shared tokens/components, no ad-hoc geometry. Native system tray, theme and reduced motion; test DPI and keyboard.
- Build and test using the pinned toolchain before each commit. Document known failures honestly.
