/** P0 read-only capability check, intentionally performs no authenticated writes. */
import { pathToFileURL } from 'node:url';
export function validateCapabilities(body) {
  const { data, meta } = body ?? {};
  if (meta?.schema !== 'yohaku.companion.presence' || meta.schemaVersion !== 2 ||
      !data?.presenceSchemaVersions?.includes(2) || data.features?.liveDesk !== true) {
    throw new Error('Companion v2 Live Desk is unavailable');
  }
  if (typeof data.minimumClientVersion !== 'string' ||
      !/^\d+\.\d+\.\d+(?:[-+][\w.-]+)?$/.test(data.minimumClientVersion)) {
    throw new Error('Invalid minimum compatible client version');
  }
  const limits = data.limits;
  for (const key of ['presencePayloadBytes', 'presenceRequestsPerMinute', 'presenceLeaseMinSeconds', 'presenceLeaseMaxSeconds', 'recommendedHeartbeatSeconds', 'maximumClockSkewSeconds']) {
    if (!Number.isSafeInteger(limits?.[key]) || limits[key] < (key === 'maximumClockSkewSeconds' ? 0 : 1)) throw new Error('Invalid capability limit: ' + key);
  }
  if (limits.presenceLeaseMinSeconds > limits.presenceLeaseMaxSeconds || limits.recommendedHeartbeatSeconds >= limits.presenceLeaseMaxSeconds) throw new Error('Inconsistent lease limits');
  return {
    schema: meta.schema, schemaVersion: meta.schemaVersion,
    minimumClientVersion: data.minimumClientVersion,
    mediaTimeline: data.features.mediaTimeline === true,
    mediaArtwork: data.features.mediaArtwork === true,
    mediaPlaybackLinks: data.features.mediaPlaybackLinks === true,
    limits,
  };
}
export function capabilityUrl(base) {
  const url = new URL(base);
  if (url.username || url.password || url.search || url.hash) throw new Error('API URL must not contain credentials, query, or fragment');
  if (url.protocol !== 'https:' && !(url.protocol === 'http:' && ['localhost','127.0.0.1','[::1]'].includes(url.hostname))) throw new Error('HTTPS is required except for loopback development');
  url.pathname = url.pathname.replace(/\/$/, '') + '/companion/capabilities';
  return url;
}
export async function probe(base, fetcher=fetch) {
  const response = await fetcher(capabilityUrl(base), { method:'GET', redirect:'error', signal:AbortSignal.timeout(10000), headers:{accept:'application/json'} });
  if (!response.ok) throw new Error('Capability check failed: HTTP ' + response.status);
  return validateCapabilities(await response.json());
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  if (!process.argv[2]) { console.error('Usage: node scripts/probe-capabilities.mjs <API base URL>'); process.exitCode=2; }
  else try { console.log(JSON.stringify(await probe(process.argv[2]), null,2)); }
  catch (error) { console.error(error.message); process.exitCode=1; }
}
