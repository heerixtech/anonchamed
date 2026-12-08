import { ed25519 } from '@noble/curves/ed25519.js';

export const topics = ['General', 'Technology', 'Privacy', 'Creative', 'Off Topic'] as const;
export type Topic = (typeof topics)[number];
export const DAY = 86_400_000;
export const MEDIA_LIMIT = 300_000;
export const EVENT_LIMIT = 12_288;
export const ZERO = '0'.repeat(64);

export type Media = { id: string; bytes: number; expires: number; sensitive: boolean };
type Base = { v: 1; thread: string; author: string; at: number };
export type Post = Base & {
  kind: 'post'; nonce: string; topic: Topic; title: string; text: string; media?: Media;
};
export type Comment = Base & { kind: 'comment'; text: string };
export type Edit = Base & { kind: 'edit'; target: string; text: string; title?: string };
export type Tombstone = Base & { kind: 'tombstone'; target: string };
export type Renew = Base & { kind: 'renew'; target: string; media: Media };
export type Reaction = Base & { kind: 'reaction'; on: boolean };
export type Report = Base & { kind: 'report'; target: string; reason: 'Spam' | 'Harassment' | 'Personal information' };
export type Rules = Base & {
  kind: 'rules'; version: number; topic?: Topic; blocked: string[]; terms: string[];
};
export type Payload = Post | Comment | Edit | Tombstone | Renew | Reaction | Report | Rules;
export type Kind = Payload['kind'];
export type Signed<T extends Payload = Payload> = { id: string; raw: string; body: T };
export type RecordEntry = Signed & { local: boolean; sample?: boolean };
export type KeyBytes = Uint8Array<ArrayBuffer>;

const textEncoder = new TextEncoder();
export const utf8 = (text: string) => textEncoder.encode(text);
export const isId = (value: unknown): value is string => typeof value === 'string' && /^[0-9a-f]{64}$/.test(value);
export const hex = (bytes: Uint8Array) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');

export function fromHex(value: string): KeyBytes {
  const bytes = new Uint8Array(value.length / 2);
  for (let i = 0; i < bytes.length; i++) bytes[i] = Number.parseInt(value.slice(i * 2, i * 2 + 2), 16);
  return bytes;
}

export async function digest(bytes: BufferSource) {
  return hex(new Uint8Array(await crypto.subtle.digest('SHA-256', bytes)));
}

export async function threadId(author: string, nonce: string) {
  return digest(utf8(`anonchamed-thread-v1:${author}:${nonce}`));
}

export async function deriveKey(seed: KeyBytes, nonce: string, label = 'thread'): Promise<KeyBytes> {
  const material = await crypto.subtle.importKey('raw', seed, 'HKDF', false, ['deriveBits']);
  const bits = await crypto.subtle.deriveBits({
    name: 'HKDF', hash: 'SHA-256', salt: fromHex(nonce), info: utf8(`anonchamed/${label}/v1`)
  }, material, 256);
  return new Uint8Array(bits);
}

export const publicKey = (key: KeyBytes) => hex(ed25519.getPublicKey(key));
export const randomId = () => hex(crypto.getRandomValues(new Uint8Array(32)));

export async function signEvent<T extends Payload>(body: T, key: KeyBytes): Promise<Signed<T>> {
  const encoded = JSON.stringify(body);
  const signature = hex(ed25519.sign(utf8(encoded), key));
  const raw = JSON.stringify({ body: encoded, signature });
  if (utf8(raw).length > EVENT_LIMIT) throw new Error('This signed record is too large.');
  return { id: await digest(utf8(raw)), raw, body };
}

export async function verifyEvent(raw: string, expectedId?: string): Promise<Signed | undefined> {
  const bytes = utf8(raw);
  if (bytes.length > EVENT_LIMIT) return;
  try {
    const envelope: unknown = JSON.parse(raw);
    if (!object(envelope) || !onlyKeys(envelope, ['body', 'signature']) || typeof envelope.body !== 'string' ||
        typeof envelope.signature !== 'string' || !/^[a-f0-9]{128}$/.test(envelope.signature)) return;
    const body: unknown = JSON.parse(envelope.body);
    if (!validPayload(body)) return;
    if (!ed25519.verify(fromHex(envelope.signature), utf8(envelope.body), fromHex(body.author), { zip215: false })) return;
    if (body.kind === 'post' && body.thread !== await threadId(body.author, body.nonce)) return;
    const id = await digest(bytes);
    if (expectedId && expectedId !== id) return;
    return { id, raw, body };
  } catch {
    return;
  }
}

const object = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value);
const onlyKeys = (value: Record<string, unknown>, allowed: readonly string[]) =>
  Object.keys(value).every((key) => allowed.includes(key));
const eventFields: Record<Kind, readonly string[]> = {
  post: ['nonce', 'topic', 'title', 'text', 'media'],
  comment: ['text'],
  edit: ['target', 'text', 'title'],
  renew: ['target', 'media'],
  tombstone: ['target'],
  reaction: ['on'],
  report: ['target', 'reason'],
  rules: ['version', 'topic', 'blocked', 'terms'],
};
const integer = (value: unknown): value is number => typeof value === 'number' && Number.isSafeInteger(value);
const bounded = (value: unknown, max: number): value is string => typeof value === 'string' && value.trim().length > 0 && value.length <= max;
const topic = (value: unknown): value is Topic => topics.some((item) => item === value);

function validMedia(value: unknown, at: number): value is Media {
  return object(value) && onlyKeys(value, ['id', 'bytes', 'expires', 'sensitive']) &&
    isId(value.id) && integer(value.bytes) && value.bytes > 0 && value.bytes <= MEDIA_LIMIT &&
    integer(value.expires) && value.expires > at && value.expires <= at + 14 * DAY && typeof value.sensitive === 'boolean';
}

function validPayload(value: unknown): value is Payload {
  if (!object(value) || value.v !== 1 || !isId(value.author) || !isId(value.thread) ||
      !integer(value.at) || value.at < 0 || value.at > Date.now() + 300_000) return false;
  const kind = value.kind;
  if (typeof kind !== 'string' || !Object.hasOwn(eventFields, kind) ||
      !onlyKeys(value, ['v', 'thread', 'author', 'at', 'kind', ...eventFields[kind as Kind]])) return false;
  switch (value.kind) {
    case 'post':
      return isId(value.nonce) && topic(value.topic) && bounded(value.title, 100) &&
        typeof value.text === 'string' && value.text.length <= 1_500 &&
        (value.media === undefined || validMedia(value.media, value.at));
    case 'comment':
      return bounded(value.text, 1_500);
    case 'edit':
      return isId(value.target) && typeof value.text === 'string' && value.text.length <= 1_500 &&
        (value.title === undefined || bounded(value.title, 100));
    case 'renew':
      return isId(value.target) && validMedia(value.media, value.at);
    case 'tombstone':
      return isId(value.target);
    case 'reaction':
      return typeof value.on === 'boolean';
    case 'report':
      return isId(value.target) && ['Spam', 'Harassment', 'Personal information'].some((item) => item === value.reason);
    case 'rules':
      return value.thread === ZERO && integer(value.version) && value.version >= 1 &&
        (value.topic === undefined || topic(value.topic)) &&
        Array.isArray(value.blocked) && value.blocked.length <= 64 && value.blocked.every(isId) &&
        Array.isArray(value.terms) && value.terms.length <= 32 && value.terms.every((term) => bounded(term, 80));
    default:
      return false;
  }
}

export function alias(author: string) {
  const names = ['Arbor', 'Cinder', 'Echo', 'Fern', 'Flux', 'Ghost', 'Haze', 'Iris', 'Lumen', 'Mist', 'Moss', 'Nova', 'Onyx', 'Rune', 'Static', 'Vesper'];
  return `${names[Number.parseInt(author.at(0) ?? '0', 16)]} ${author.slice(-3).toUpperCase()}`;
}

export type Filters = { words: string[]; blocked: string[]; hideSensitive: boolean; lists: Signed<Rules>[] };
export type ReplyView = { id: string; text: string; at: number; author: string; edited: boolean };
export type ThreadView = {
  id: string; postId: string; nonce: string; author: string; at: number; topic: Topic;
  title: string; text: string; media?: Media; replies: ReplyView[]; votes: string[];
  local: boolean; sample: boolean; edited: boolean;
};

export function newer(a: Pick<Signed, 'id' | 'body'>, b: Pick<Signed, 'id' | 'body'>) {
  return a.body.at - b.body.at || a.id.localeCompare(b.id);
}

export function projectThreads(entries: RecordEntry[], filters: Filters): ThreadView[] {
  const events = new Map<string, RecordEntry[]>();
  for (const record of entries) {
    if (record.body.kind === 'rules') continue;
    const group = events.get(record.body.thread);
    if (group) group.push(record);
    else events.set(record.body.thread, [record]);
  }
  const threads: ThreadView[] = [];
  for (const [id, records] of events) {
    records.sort(newer);
    const root = records.find((record) => record.body.kind === 'post');
    if (!root || root.body.kind !== 'post') continue;
    const post = root.body;
    let title = post.title;
    let text = post.text;
    let media = post.media;
    let removed = false;
    let edited = false;
    const replies = new Map<string, ReplyView>();
    const erased = new Set<string>();
    const votes = new Map<string, boolean>();
    const rules = filters.lists.filter((list) => !list.body.topic || list.body.topic === post.topic);
    const ids = new Set([...filters.blocked, ...rules.flatMap((list) => list.body.blocked)]);
    const words = [...filters.words, ...rules.flatMap((list) => list.body.terms)].map((word) => word.toLowerCase());
    const hidden = (value: string) => words.some((word) => word && value.toLowerCase().includes(word));

    for (const { id: eventId, body } of records) {
      if (body.kind === 'comment' && body.at >= post.at) {
        replies.set(eventId, { id: eventId, text: body.text, at: body.at, author: body.author, edited: false });
      }
    }
    for (const { body } of records) {
      if (body.at < post.at) continue;
      switch (body.kind) {
        case 'reaction':
          if (body.author !== post.author) votes.set(body.author, body.on);
          break;
        case 'edit':
        case 'tombstone':
        case 'renew': {
          if (body.target === root.id && body.author === post.author) {
            if (body.kind === 'tombstone') removed = true;
            if (body.kind === 'edit') {
              title = body.title ?? title;
              text = body.text;
              edited = true;
            }
            if (body.kind === 'renew' && post.media && body.media.id === post.media.id &&
                body.media.bytes === post.media.bytes && body.media.sensitive === post.media.sensitive &&
                body.media.expires > (media?.expires ?? 0)) media = body.media;
          } else {
            const reply = replies.get(body.target);
            if (reply && reply.author === body.author && body.at >= reply.at) {
              if (body.kind === 'tombstone') erased.add(body.target);
              if (body.kind === 'edit' && !body.title && body.text.trim()) {
                reply.text = body.text;
                reply.edited = true;
              }
            }
          }
        }
      }
    }
    if (removed || ids.has(root.id) || ids.has(id) || hidden(`${title}\n${text}`)) continue;
    threads.push({
      id, postId: root.id, author: post.author, at: post.at, topic: post.topic, nonce: post.nonce,
      title, text, media, edited, local: root.local, sample: !!root.sample,
      replies: [...replies.values()].filter((reply) => !erased.has(reply.id) && !ids.has(reply.id) && !hidden(reply.text)),
      votes: [...votes].filter(([, active]) => active).map(([author]) => author)
    });
  }
  return threads;
}

export const mediaExpiry = (thread: ThreadView) =>
  thread.media ? thread.media.expires + (thread.votes.length >= 3 ? DAY : 0) : 0;
