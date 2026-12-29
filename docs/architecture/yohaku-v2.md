# Companion v2 contract notes (P0)

References: [official client API notes](https://github.com/Innei/YohakuCompanion/blob/main/API.md), [Mix Space configuration](https://mx-space.js.org/docs/themes/yohaku/config/), the public Companion v2 contract as verified against a compatible Core.

- GET `/companion/capabilities`: negotiate support, schema `yohaku.companion.presence` v2, limits and heartbeat.
- Owner generates one-time pairing code. POST `/companion/pairings/claim` with `pairingCode`, `deviceName` (trimmed NFC, <=120 Unicode scalars); response `deviceId`, `deviceToken`, `scopes`, `nextSequence`. Pairing alone does not enable sharing. Require `companion:presence:write`.
- PUT `/companion/presence`, POST `/companion/presence/clear`; Bearer device token, JSON, `X-Yohaku-Companion-Version` minimum 1.7.3 in inspected server. Own product version separate; validate the compatibility header semantics before implementation. Do not claim official app identity.
- Required meta: schema, schemaVersion, requestId, deviceId, sequence, observedAt (UTC ISO datetime exactly milliseconds). Request ID UUID/ULID. Sequence within JS safe integer. Device ID must match token. 32 KiB maximum request; 30 requests/min; negotiated lease 30-120s, recommended heartbeat 30s, clock skew max 30s.
- Presence data: availability active/idle, lease.ttlSeconds, application nullable, media nullable. Active requires at least one; idle both null. Application displayName with nullable activity/window/icon; window always null for this product's V1. Media sessionId, kind, nullable title/artist/album/player (at least title or artist), playback state/durationMs/positionMs/sampledAt/rate, nullable artwork/link. Paused rate 0, playing positive <=4. Unknown timing null, not fabricated. Unicode NFC, length clamp. Artwork optional, HTTPS with negotiated capability; no raw bytes. Do not enable artwork without explicit hosting/consent.
- GET `/companion/presence/public` verifies projection. Test only with synthetic metadata against isolated target first. Never write to actual owner's public endpoint until approved.

Compatibility scope: generic server URL, no fixed site domain, no administrator token. Keep server credentials from renderer; no redirect forwarding of Authorization. Tests for malformed, unsupported, rate limit, revoked, ambiguous retry, cancel, lease and clear ordering.
