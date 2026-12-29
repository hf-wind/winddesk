# Contributing

WindDesk is an independent Windows presence solution maintained by hf-wind. Issues and pull requests are welcome.

- Start with [architecture](docs/architecture/overview.md) and [design](docs/design/ui.md).
- Use separate compiled source and destination modules. Keep raw observations, credentials and app identifiers outside public snapshots/renderer.
- Treat user consent, cancellation, lock/sleep, stale requests and sequence durability as correctness requirements. Never silently enable sharing, autostart or source capture.
- Keep fixture data synthetic. Do not add a live server URL, pairing code, token, real song history, screenshot containing personal metadata, or local credential store to Git.
- Run `scripts/verify.ps1` on Windows before submitting. Include isolated tests for behavior changes and a screenshot for UI changes.
- Follow shared design tokens and existing components; no ad hoc styling. Honor system theme, reduced motion, keyboard and error states.
- Do not introduce provider-specific behavior in the core. New destinations should validate compatibility and consume only sanitized data.

Small, focused pull requests are preferred. Explain implementation and tests, with actual limitations.
