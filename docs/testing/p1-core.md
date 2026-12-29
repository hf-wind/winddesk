# P1 first core milestone

- Rust workspace: 18 tests pass (6 privacy/normalization, 8 v2 codec/negotiation, 4 native timeline/consent).
- Native media source actually ran with zero sessions and no current media; live player metadata unverified until a player supplies a session.
- 8 read-only JS capability tests pass.
- 17 synthetic local Core schema checks plus 3 exact Rust-generated active/idle/clear fixtures pass.
- Total 46 checks, Rust format and Clippy -D warnings pass. No real pairing, heartbeat, public write, remote deployment, credentials or production site edits.
- Next gate: serialized authenticated transport, encrypted credential persistence, durable sequence and retry rules, isolated lifecycle tests; then UI.
