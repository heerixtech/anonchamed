import { readMedia, saveMedia, type Peer } from './db';
import { imageDimensions } from './image-format';
import { digest, EVENT_LIMIT, isId, MEDIA_LIMIT, verifyEvent, type Kind, type Media, type RecordEntry } from './social';

export type IndexEntry = { id: string; thread: string; kind: Kind; at: number; sources: string[] };
const kinds = ['post', 'comment', 'reaction', 'edit', 'tombstone', 'renew', 'report', 'rules'];

export function peerUrl(input: string) {
  const url = new URL(input.trim());
  if (url.username || url.password || url.search || url.hash ||
      (url.protocol !== 'https:' && !(url.protocol === 'http:' && ['127.0.0.1', 'localhost', '[::1]'].includes(url.hostname)))) {
    throw new Error('Use an HTTPS endpoint or a loopback HTTP address.');
  }
  return url.href.replace(/\/+$/, '');
}

export function onionGatewayUrl(input: string) {
  const url = new URL(peerUrl(input));
  if (url.protocol !== 'http:' || !['127.0.0.1', '[::1]'].includes(url.hostname) ||
      !url.port || url.pathname !== '/') {
    throw new Error('Use an HTTP loopback address with an explicit port for the onion gateway.');
  }
  return url.origin;
}

export function selectPeers(peers: Peer[], onionOnly: boolean) {
  return peers.filter((peer) => !onionOnly || peer.onion === true);
}

async function request(url: string, timeout: number, signal?: AbortSignal, init: RequestInit = {}) {
  const deadline = AbortSignal.timeout(timeout);
  const response = await fetch(url, {
    ...init, signal: signal ? AbortSignal.any([signal, deadline]) : deadline, cache: 'no-store',
    credentials: 'omit', referrerPolicy: 'no-referrer', redirect: 'error',
  });
  if (!response.ok) throw new Error(`Node returned ${response.status}.`);
  return response;
}

async function bounded(response: Response, limit: number): Promise<Uint8Array<ArrayBuffer>> {
  if (Number(response.headers.get('Content-Length')) > limit) throw new Error('Node response exceeded its size limit.');
  const reader = response.body?.getReader();
  if (!reader) throw new Error('The node returned no body.');
  const buffer = new Uint8Array(limit);
  let used = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return buffer.slice(0, used);
      if (used + value.length > limit) throw new Error('Node response exceeded its size limit.');
      buffer.set(value, used);
      used += value.length;
    }
  } finally {
    await reader.cancel().catch(() => {});
  }
}

const text = new TextDecoder('utf-8', { fatal: true });

async function peerRequest(peer: Peer, path: string, signal?: AbortSignal, init?: RequestInit) {
  if (peer.onion) {
    const url = onionGatewayUrl(peer.url);
    const marker = await request(`${url}/v1/route`, 4_000, signal);
    if (text.decode(await bounded(marker, 32)) !== 'tor-onion-v1') throw new Error('Missing onion gateway marker.');
    return request(`${url}${path}`, 23_000, signal, init);
  }
  return request(`${peer.url}${path}`, 4_000, signal, init);
}

async function indexAt(peer: Peer, signal?: AbortSignal): Promise<IndexEntry[]> {
  const raw: unknown = JSON.parse(text.decode(await bounded(await peerRequest(peer, '/v1/index', signal), 90_000)));
  if (!Array.isArray(raw) || raw.length > 256) throw new Error('Invalid node index.');
  return raw.flatMap((item) => {
    if (!item || !isId(item.id) || !isId(item.thread) || !kinds.includes(item.kind) ||
        !Number.isSafeInteger(item.at) || item.at < 0 || item.at > Date.now() + 300_000) return [];
    return [{ id: item.id, thread: item.thread, kind: item.kind, at: item.at, sources: [peer.url] }];
  });
}

export async function discover(peers: Peer[], signal?: AbortSignal) {
  const results = await Promise.allSettled(peers.map((peer) => indexAt(peer, signal)));
  const entries = new Map<string, IndexEntry>();
  const reachable = new Set<string>();
  for (const [index, result] of results.entries()) {
    if (result.status !== 'fulfilled') continue;
    reachable.add(peers[index].url);
    for (const entry of result.value) {
      const known = entries.get(entry.id);
      if (!known) entries.set(entry.id, entry);
      else known.sources.push(...entry.sources);
    }
  }
  return { reachable, entries: [...entries.values()].sort((a, b) => b.at - a.at || a.id.localeCompare(b.id)) };
}

export async function downloadRecords(headers: IndexEntry[], peers: Peer[], signal?: AbortSignal) {
  const records: RecordEntry[] = [];
  const sources = new Map(peers.map((peer) => [peer.url, peer]));
  for (let offset = 0; offset < headers.length; offset += 6) {
    const batch = await Promise.all(headers.slice(offset, offset + 6).map(async (header) => {
      for (const source of header.sources) {
        const peer = sources.get(source);
        if (!peer || signal?.aborted) continue;
        try {
          const raw = text.decode(await bounded(await peerRequest(peer, `/v1/objects/${header.id}`, signal), EVENT_LIMIT));
          const signed = await verifyEvent(raw, header.id);
          if (signed?.body.thread === header.thread && signed.body.kind === header.kind && signed.body.at === header.at) {
            return { ...signed, local: false };
          }
        } catch {
          // A bad or unavailable node does not prevent trying another source.
        }
      }
      return undefined;
    }));
    records.push(...batch.filter((record): record is RecordEntry => !!record));
  }
  return records;
}

export async function loadImage(media: Media, sources: Peer[], signal?: AbortSignal) {
  const local = await readMedia(media.id);
  if (local) return local;
  for (const peer of sources) {
    if (signal?.aborted) return;
    try {
      const bytes = await bounded(await peerRequest(peer, `/v1/objects/${media.id}`, signal), MEDIA_LIMIT);
      if (bytes.length !== media.bytes || await digest(bytes) !== media.id) continue;
      const { format, width, height } = imageDimensions(bytes);
      if (format !== 'webp' || width < 1 || height < 1 || Math.max(width, height) > 1280) continue;
      const blob = new Blob([bytes], { type: 'image/webp' });
      await saveMedia(media.id, blob);
      return blob;
    } catch {
      // Try other independently configured copies.
    }
  }
}

async function upload(peer: Peer, body: Blob | string, id: string, signal?: AbortSignal) {
  const response = await peerRequest(peer, '/v1/objects', signal, {
    method: 'POST', body, headers: { 'Content-Type': 'application/octet-stream' },
  });
  if (text.decode(await bounded(response, 64)) !== id) throw new Error('The node returned an unexpected content ID.');
}

export async function publish(record: RecordEntry, peers: Peer[], signal?: AbortSignal) {
  if (signal?.aborted || !await verifyEvent(record.raw, record.id)) return 0;
  const results = await Promise.allSettled(peers.filter((peer) => peer.publish).map(async (peer) => {
    if ((record.body.kind === 'post' || record.body.kind === 'renew') && record.body.media) {
      const media = await readMedia(record.body.media.id);
      if (!media) throw new Error('The attached image is missing from local storage.');
      await upload(peer, media, record.body.media.id, signal);
    }
    await upload(peer, record.raw, record.id, signal);
  }));
  return results.filter((result) => result.status === 'fulfilled').length;
}
