import { addSetting, saveSetting, setting } from './db';
import { fromHex, hex, utf8, type KeyBytes } from './social';

type Vault = { key: CryptoKey; iv: KeyBytes; ciphertext: ArrayBuffer };
const context = utf8('anonchamed-identity-backup-v1');

async function encrypt(key: CryptoKey, seed: KeyBytes) {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  return { iv, ciphertext: await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: context }, key, seed) };
}

async function decrypt(key: CryptoKey, iv: KeyBytes, ciphertext: BufferSource): Promise<KeyBytes> {
  const seed = new Uint8Array(await crypto.subtle.decrypt({ name: 'AES-GCM', iv, additionalData: context }, key, ciphertext));
  if (seed.length !== 32) throw new Error('Invalid identity backup.');
  return seed;
}

async function wrapForDevice(seed: KeyBytes): Promise<Vault> {
  const key = await crypto.subtle.generateKey({ name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']);
  return { key, ...await encrypt(key, seed) };
}

export async function localIdentity() {
  const stored = await setting<Vault>('identity-v1');
  if (stored) return decrypt(stored.key, stored.iv, stored.ciphertext);
  const seed = crypto.getRandomValues(new Uint8Array(32));
  try {
    await addSetting('identity-v1', await wrapForDevice(seed));
    return seed;
  } catch (error) {
    if (!(error instanceof DOMException) || error.name !== 'ConstraintError') throw error;
    const existing = await setting<Vault>('identity-v1');
    if (!existing) throw error;
    return decrypt(existing.key, existing.iv, existing.ciphertext);
  }
}

async function backupKey(passphrase: string, salt: KeyBytes) {
  if (passphrase.length < 10 || passphrase.length > 256) throw new Error('Use a passphrase of 10–256 characters.');
  const password = await crypto.subtle.importKey('raw', utf8(passphrase), 'PBKDF2', false, ['deriveKey']);
  return crypto.subtle.deriveKey(
    { name: 'PBKDF2', hash: 'SHA-256', salt, iterations: 600_000 },
    password, { name: 'AES-GCM', length: 256 }, false, ['encrypt', 'decrypt']
  );
}

export async function exportIdentity(seed: KeyBytes, passphrase: string) {
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const { iv, ciphertext } = await encrypt(await backupKey(passphrase, salt), seed);
  return JSON.stringify({ v: 1, salt: hex(salt), iv: hex(iv), ciphertext: hex(new Uint8Array(ciphertext)) });
}

export async function restoreIdentity(raw: string, passphrase: string) {
  if (raw.length > 1_024) throw new Error('Invalid identity backup.');
  const backup = JSON.parse(raw) as { v?: number; salt?: string; iv?: string; ciphertext?: string } | null;
  if (backup?.v !== 1 || typeof backup.salt !== 'string' || !/^[a-f0-9]{32}$/.test(backup.salt) ||
      typeof backup.iv !== 'string' || !/^[a-f0-9]{24}$/.test(backup.iv) ||
      typeof backup.ciphertext !== 'string' || !/^[a-f0-9]{96}$/.test(backup.ciphertext)) {
    throw new Error('Invalid identity backup.');
  }
  const seed = await decrypt(await backupKey(passphrase, fromHex(backup.salt)), fromHex(backup.iv), fromHex(backup.ciphertext))
    .catch(() => { throw new Error('The backup or passphrase could not be verified.'); });
  await saveSetting('identity-v1', await wrapForDevice(seed));
  return seed;
}
