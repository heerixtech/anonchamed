import { afterEach, expect, it, vi } from 'vitest';
import { discover, downloadRecords, onionGatewayUrl, publish, selectPeers } from './peers';
import { publicKey, signEvent, threadId, ZERO } from './social';

const onion = { url: 'http://127.0.0.1:4811', publish: true, onion: true };
const direct = { url: 'https://peer.example', publish: true };
afterEach(() => vi.unstubAllGlobals());

it('fails closed in onion-only mode with old settings, unavailable routes, or an onion marker mismatch', async () => {
  expect(selectPeers([direct], true)).toEqual([]);
  expect(() => onionGatewayUrl(direct.url)).toThrow();
  expect(() => onionGatewayUrl(onion.url + '/path')).toThrow();
  const fetch = vi.fn(() => Promise.resolve(new Response('wrong marker')));
  vi.stubGlobal('fetch', fetch);
  const peers = selectPeers([direct, onion], true);
  const header = { id: ZERO, thread: ZERO, kind: 'comment' as const, at: 123, sources: [direct.url, onion.url] };
  const key = new Uint8Array(32).fill(7);
  const author = publicKey(key);
  const signed = await signEvent({
    v: 1, kind: 'post', thread: await threadId(author, ZERO), author, at: 123, nonce: ZERO,
    topic: 'Privacy', title: 'Fixture', text: 'Fixture',
  }, key);
  expect((await discover(peers)).reachable.size).toBe(0);
  expect(await downloadRecords([header], peers)).toEqual([]);
  expect(await publish({ ...signed, local: true }, peers)).toBe(0);
  expect(fetch.mock.calls).toHaveLength(3);
  expect(fetch).toHaveBeenCalledWith(onion.url + '/v1/route',
    expect.objectContaining({ redirect: 'error', credentials: 'omit' }));
  expect(fetch.mock.calls.every((call: unknown[]) => call[0] === onion.url + '/v1/route')).toBe(true);
});
