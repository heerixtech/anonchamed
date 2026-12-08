import type { RecordEntry, Signed, Rules, Topic } from './social';

export type Peer = { url: string; publish: boolean; onion?: boolean };
export type Preferences = {
  peers: Peer[];
  onionOnly: boolean;
  words: string[];
  blocked: string[];
  hideSensitive: boolean;
  topics: Topic[];
  lists: Signed<Rules>[];
};
export type Activity = { at: number; action: string; thread: string; topic?: Topic };

export const defaults: Preferences = {
  peers: [], onionOnly: false, words: [], blocked: [], hideSensitive: true, topics: [], lists: []
};

let pending: Promise<IDBDatabase> | undefined;

function database() {
  if (!pending) pending = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('anonchamed-social', 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore('state');
      request.result.createObjectStore('events', { keyPath: 'id' });
      request.result.createObjectStore('media');
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => {
      pending = undefined;
      reject(request.error);
    };
  });
  return pending;
}

async function read<T>(name: string, key?: string): Promise<T> {
  const db = await database();
  return new Promise((resolve, reject) => {
    const store = db.transaction(name).objectStore(name);
    const query = key === undefined ? store.getAll() : store.get(key);
    query.onsuccess = () => resolve(query.result as T);
    query.onerror = () => reject(query.error);
  });
}

async function write(name: string, handler: (store: IDBObjectStore) => void) {
  const db = await database();
  await new Promise<void>((resolve, reject) => {
    const transaction = db.transaction(name, 'readwrite');
    transaction.oncomplete = () => resolve();
    transaction.onabort = () => reject(transaction.error);
    transaction.onerror = () => reject(transaction.error);
    handler(transaction.objectStore(name));
  });
}

export const setting = <T>(key: string) => read<T | undefined>('state', key);
export const saveSetting = (key: string, value: unknown) => write('state', (store) => { store.put(value, key); });
export const addSetting = (key: string, value: unknown) => write('state', (store) => { store.add(value, key); });
export const loadEvents = () => read<RecordEntry[]>('events');
export const readMedia = (id: string) => read<Blob | undefined>('media', id);
export const saveMedia = (id: string, blob: Blob) => write('media', (store) => { store.put(blob, id); });

export async function saveEvents(records: RecordEntry[]) {
  await write('events', (store) => {
    for (const record of records) {
      const previous = store.get(record.id);
      previous.onsuccess = () => {
        const existing = previous.result as RecordEntry | undefined;
        if (!existing?.local || record.local) store.put(record);
      };
    }
  });
}
