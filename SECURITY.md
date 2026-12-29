# Security

WindDesk shares presence only after explicit opt-in. The device token remains in current-user Windows DPAPI storage and is not supplied to the webview. HTTPS is required for non-loopback endpoints. The application never records audio or screen content, collects window titles or stores activity history.

The current v0.1.x preview is under development. Report suspected vulnerabilities privately through GitHub private vulnerability reporting if enabled, or ask the maintainers for a private reporting route. Do not include keys, real pairing codes, private music metadata, or reproducible personal information in public reports.

If sharing is no longer desired, pause immediately, disconnect locally, then revoke the device in the destination admin. Server leases provide a fallback when the client cannot clear a remote state.
