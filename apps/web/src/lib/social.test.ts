import { describe, expect, it } from 'vitest';
import { ed25519 } from '@noble/curves/ed25519.js';
import {
  DAY, deriveKey, fromHex, hex, mediaExpiry, projectThreads, publicKey, signEvent, threadId, utf8, verifyEvent, ZERO,
  type Payload, type RecordEntry, type Signed, type Rules
} from './social';
import { imageDimensions } from './image-format';

const seed = new Uint8Array(32).fill(1);
const other = new Uint8Array(32).fill(2);
const nonce = hex(new Uint8Array(32).fill(3));
const anotherNonce = hex(new Uint8Array(32).fill(4));
const filters = { words: [], blocked: [], hideSensitive: true, lists: [] };
const local = (event: Signed): RecordEntry => ({ ...event, local: true });

async function fixture() {
  const key = await deriveKey(seed, nonce);
  const stranger = await deriveKey(other, nonce);
  const author = publicKey(key);
  const thread = await threadId(author, nonce);
  const at = Date.now() - 1000;
  const post = await signEvent({
    v: 1, kind: 'post', author, thread, nonce, at, topic: 'Creative', title: 'A thread', text: 'Example'
  }, key);
  return { key, stranger, author, thread, at, post };
}

describe('signed thread records', () => {
  it('keeps settlement vouchers and wallet metadata out of social events', async () => {
    const { key, post, author } = await fixture();
    const wallet = new Uint8Array(32).fill(9);
    const walletPublicKey = publicKey(wallet);
    expect(walletPublicKey).not.toBe(author);

    // The fixture uses the pallet's fixed domain followed by genesis, channel ID, and amount.
    const voucher = new Uint8Array(30 + 32 + 8 + 16);
    voucher.set(utf8('anonchamed/resource-voucher/v1'));
    voucher.fill(42, 30, 62);
    new DataView(voucher.buffer).setBigUint64(62, 1n, true);
    new DataView(voucher.buffer).setBigUint64(70, 500n, true);
    const paymentSignature = ed25519.sign(voucher, wallet);
    expect(ed25519.verify(paymentSignature, voucher, fromHex(walletPublicKey))).toBe(true);
    expect(ed25519.verify(paymentSignature, voucher, fromHex(author))).toBe(false);

    const envelope = JSON.parse(post.raw);
    const socialSignature = fromHex(envelope.signature);
    expect(ed25519.verify(socialSignature, voucher, fromHex(walletPublicKey))).toBe(false);
    expect(await verifyEvent(JSON.stringify({ ...envelope, signature: hex(paymentSignature) }))).toBeUndefined();
    expect(await verifyEvent(JSON.stringify({ ...envelope, receipt: hex(paymentSignature) }))).toBeUndefined();
    const embeddedWallet = await signEvent({ ...post.body, wallet: walletPublicKey }, key);
    const embeddedReceipt = await signEvent({
      ...post.body, media: { id: ZERO, bytes: 150, expires: post.body.at + DAY, sensitive: false, receipt: hex(paymentSignature) },
    }, key);
    expect(await verifyEvent(embeddedWallet.raw)).toBeUndefined();
    expect(await verifyEvent(embeddedReceipt.raw)).toBeUndefined();
  });

  it('uses stable thread keys and rejects tampering and root takeover', async () => {
    const { key, stranger, post } = await fixture();
    expect(publicKey(await deriveKey(seed, nonce))).toBe(publicKey(key));
    expect(publicKey(await deriveKey(seed, anotherNonce))).not.toBe(publicKey(key));
    expect(await verifyEvent(post.raw, post.id)).toEqual(post);
    expect(await verifyEvent(post.raw, ZERO)).toBeUndefined();
    expect(await verifyEvent(post.raw.replace('Example', 'Tampered'))).toBeUndefined();
    const takeover = await signEvent({ ...post.body, author: publicKey(stranger) }, stranger);
    expect(await verifyEvent(takeover.raw)).toBeUndefined();
  });

  it('keeps author-only actions and applies signed removals', async () => {
    const { key, stranger, author, thread, at, post } = await fixture();
    const attempted = await signEvent({
      v: 1, kind: 'edit', thread, at: at + 1, author: publicKey(stranger),
      target: post.id, title: 'Forged', text: 'Forged'
    }, stranger);
    const edit = await signEvent({
      v: 1, kind: 'edit', thread, at: at + 2, author, target: post.id, title: 'Edited title', text: 'New text'
    }, key);
    const removed = await signEvent({ v: 1, kind: 'tombstone', thread, at: at + 3, author, target: post.id }, key);
    expect(projectThreads([local(attempted), local(post)], filters)[0]?.title).toBe('A thread');
    expect(projectThreads([local(edit), local(post)], filters)[0]?.title).toBe('Edited title');
    expect(projectThreads([local(removed), local(edit), local(post)], filters)).toHaveLength(0);
  });

  it('counts each thread author’s latest reaction once and scopes signed moderation by topic', async () => {
    const { stranger, thread, at, post } = await fixture();
    const reaction: Payload = { v: 1, kind: 'reaction', thread, at: at + 1, author: publicKey(stranger), on: true };
    const first = await signEvent(reaction, stranger);
    const second = await signEvent({ ...reaction, at: at + 2, on: true }, stranger);
    const removed = await signEvent({ ...reaction, at: at + 3, on: false }, stranger);
    expect(projectThreads([local(post), local(first), local(second)], filters)[0]?.votes).toHaveLength(1);
    expect(projectThreads([local(post), local(second), local(removed)], filters)[0]?.votes).toHaveLength(0);

    const rule: Rules = { v: 1, kind: 'rules', thread: ZERO, at, author: publicKey(stranger),
      version: 1, topic: 'Privacy', blocked: [post.id], terms: [] };
    const otherTopic = await signEvent(rule, stranger);
    const sameTopic = await signEvent({ ...rule, topic: 'Creative' }, stranger);
    expect(await verifyEvent(sameTopic.raw)).toEqual(sameTopic);
    expect(projectThreads([local(post)], { ...filters, lists: [otherTopic] })).toHaveLength(1);
    expect(projectThreads([local(post)], { ...filters, lists: [sameTopic] })).toHaveLength(0);
    expect(projectThreads([local(post)], { ...filters, words: ['example'] })).toHaveLength(0);
  });

  it('allows attachment renewal only from the author and only for the same digest', async () => {
    const { post, key, stranger, author, thread, at } = await fixture();
    const withMedia = await signEvent({ ...post.body, media: { id: ZERO, bytes: 150, expires: at + DAY, sensitive: false } }, key);
    const changed = await signEvent({
      v: 1, kind: 'renew', thread, author, at: at + 1,
      target: withMedia.id, media: { ...withMedia.body.media, id: nonce, expires: at + 3 * DAY }
    }, key);
    const foreign = await signEvent({ ...changed.body, author: publicKey(stranger), media: { ...withMedia.body.media, expires: at + 3 * DAY } }, stranger);
    const renewed = await signEvent({ ...changed.body, media: { ...withMedia.body.media, expires: at + 2 * DAY } }, key);
    expect(mediaExpiry(projectThreads([local(withMedia), local(changed), local(foreign)], filters)[0])).toBe(at + DAY);
    expect(mediaExpiry(projectThreads([local(withMedia), local(renewed)], filters)[0])).toBe(at + 2 * DAY);
  });

  it('rejects unsupported image formats before decoding', () => {
    expect(() => imageDimensions(new TextEncoder().encode('<svg></svg>'))).toThrow(/JPEG/);
  });
});
