import { useEffect, useMemo, useRef, useState, type FormEvent } from 'react';
import {
  Bookmark,
  Clock3,
  Compass,
  Fingerprint,
  Hash,
  House,
  ImagePlus,
  ListFilter,
  MessageSquare,
  Plus,
  Radio,
  RefreshCw,
  Search,
  Settings2,
  ShieldCheck,
  Sparkles,
  ThumbsUp,
  Trash2,
  TrendingUp,
  X,
} from 'lucide-react';
import Avatar from './lib/Avatar';
import Media from './lib/Media';
import Panel from './lib/Panel';
import { compressImage } from './lib/compress';
import {
  defaults,
  loadEvents,
  readMedia,
  saveEvents,
  saveMedia,
  saveSetting,
  setting,
  type Activity,
  type Preferences,
} from './lib/db';
import { demoFeed } from './lib/demo';
import { exportIdentity, localIdentity, restoreIdentity } from './lib/identity';
import {
  discover,
  downloadRecords,
  onionGatewayUrl,
  peerUrl,
  publish,
  selectPeers,
  type IndexEntry,
} from './lib/peers';
import {
  alias,
  DAY,
  deriveKey,
  digest,
  mediaExpiry,
  newer,
  projectThreads,
  publicKey,
  randomId,
  signEvent,
  threadId,
  topics,
  verifyEvent,
  ZERO,
  type KeyBytes,
  type Media as Attachment,
  type Payload,
  type RecordEntry,
  type Rules,
  type Signed,
  type ThreadView,
  type Topic,
} from './lib/social';

type Section = 'feed' | 'topics' | 'local' | 'activity';
type Sort = 'For you' | 'Latest' | 'Trending';
const routes = [
  { id: 'feed', title: 'The commons', icon: House },
  { id: 'topics', title: 'Explore topics', icon: Hash },
  { id: 'local', title: 'Local feed', icon: Bookmark },
  { id: 'activity', title: 'My activity', icon: Clock3 },
] as const;
const sorts = [
  { name: 'For you', icon: Sparkles },
  { name: 'Latest', icon: Clock3 },
  { name: 'Trending', icon: TrendingUp },
] as const;

export default function App() {
  const [section, setSection] = useState<Section>('feed');
  const [sort, setSort] = useState<Sort>('For you');
  const [topicFilter, setTopicFilter] = useState<Topic | undefined>();
  const [search, setSearch] = useState('');
  const searchInput = useRef<HTMLInputElement>(null);
  const [preferences, setPreferences] = useState<Preferences>(defaults);
  const [entries, setEntries] = useState<RecordEntry[]>([]);
  const [activity, setActivity] = useState<Activity[]>([]);
  const key = useRef<KeyBytes | undefined>(undefined);
  const [ready, setReady] = useState(false);
  const [now, setNow] = useState(Date.now());
  const [connected, setConnected] = useState(0);
  const [catalog, setCatalog] = useState<IndexEntry[]>([]);
  const [syncing, setSyncing] = useState(false);
  const [status, setStatus] = useState('');
  const [notice, setNotice] = useState('');
  const noticeTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [online, setOnline] = useState(true);

  const [compose, setCompose] = useState(false);
  const [settings, setSettings] = useState(false);
  const [nodes, setNodes] = useState(false);
  const [threadOpen, setThreadOpen] = useState(false);
  const [threadKey, setThreadKey] = useState('');
  const [ownAuthor, setOwnAuthor] = useState('');
  const [reporting, setReporting] = useState(false);
  const [reportType, setReportType] = useState<'Spam' | 'Harassment' | 'Personal information'>('Spam');
  const [comment, setComment] = useState('');
  const [busy, setBusy] = useState(false);
  const [actionError, setActionError] = useState('');

  const [title, setTitle] = useState('');
  const [body, setBody] = useState('');
  const [topic, setTopic] = useState<Topic>('General');
  const [draftImage, setDraftImage] = useState<Blob | undefined>();
  const [draftPreview, setDraftPreview] = useState('');
  const [sensitive, setSensitive] = useState(false);
  const [compressing, setCompressing] = useState(false);
  const [editing, setEditing] = useState<{ thread: ThreadView; target: string } | undefined>();

  const [nodeInput, setNodeInput] = useState('');
  const [allowPublish, setAllowPublish] = useState(false);
  const [onionGateway, setOnionGateway] = useState(false);
  const networkRequests = useRef(new AbortController());
  const activePeers = useMemo(
    () => selectPeers(preferences.peers, preferences.onionOnly),
    [preferences.peers, preferences.onionOnly],
  );
  const [nodeError, setNodeError] = useState('');
  const [words, setWords] = useState('');
  const [rulesText, setRulesText] = useState('');
  const [rulesTopic, setRulesTopic] = useState<'All topics' | Topic>('All topics');
  const [passphrase, setPassphrase] = useState('');
  const [backupFile, setBackupFile] = useState<File | undefined>();
  const [prefsError, setPrefsError] = useState('');

  const threads = useMemo(() => projectThreads(entries, preferences), [entries, preferences]);
  const selected = threads.find((thread) => thread.id === threadKey);
  const historyTopics = Object.fromEntries(
    topics.map((value) => [
      value,
      activity.filter((item) => item.topic === value).length + (preferences.topics.includes(value) ? 6 : 0),
    ]),
  ) as Record<Topic, number>;
  const thread = selected;
  const results = useMemo(() => {
    const query = search.trim().toLowerCase();
    return threads
      .filter(
        (thread) =>
          (!topicFilter || thread.topic === topicFilter) &&
          (section !== 'local' || !thread.sample) &&
          (!query || `${thread.title} ${thread.text} ${thread.topic}`.toLowerCase().includes(query)),
      )
      .sort((a, b) => {
        if (sort === 'Trending') {
          const score = (thread: ThreadView) =>
            (thread.votes.length + thread.replies.length * 2) /
            (2 + Math.max(0, now - thread.at) / 3_600_000);
          return score(b) - score(a) || b.at - a.at;
        }
        if (sort === 'For you')
          return (
            Number(a.sample) - Number(b.sample) ||
            historyTopics[b.topic] - historyTopics[a.topic] ||
            b.at - a.at
          );
        return b.at - a.at;
      });
  }, [threads, search, topicFilter, section, sort, now, preferences.topics, activity]);

  const preferencesRef = useRef(preferences);
  const activityRef = useRef(activity);
  const openThreadId = useRef('');
  const sharedOpened = useRef(false);
  const syncInProgress = useRef(false);

  useEffect(() => {
    let active = true;
    const updateOnline = () => setOnline(navigator.onLine);
    updateOnline();
    window.addEventListener('online', updateOnline);
    window.addEventListener('offline', updateOnline);
    window.addEventListener('keydown', keyboard);
    const clock = setInterval(() => setNow(Date.now()), 15_000);
    void (async () => {
      try {
        const [identity, saved, savedPreferences, log] = await Promise.all([
          localIdentity(),
          loadEvents(),
          setting<Preferences>('preferences'),
          setting<Activity[]>('activity'),
        ]);
        if (!active) return;
        const initialEntries = saved.length ? saved : await demoFeed();
        if (!saved.length) await saveEvents(initialEntries);
        if (!active) return;
        key.current = identity;
        preferencesRef.current = { ...defaults, ...savedPreferences };
        activityRef.current = log ?? [];
        setPreferences(preferencesRef.current);
        setActivity(activityRef.current);
        setEntries(initialEntries);
        setReady(true);
      } catch (error) {
        if (active) notify(errorMessage(error, 'Could not open local storage.'));
      }
    })();
    return () => {
      active = false;
      clearInterval(clock);
      clearTimeout(noticeTimer.current);
      networkRequests.current.abort();
      window.removeEventListener('online', updateOnline);
      window.removeEventListener('offline', updateOnline);
      window.removeEventListener('keydown', keyboard);
    };
  }, []);

  useEffect(() => {
    if (!draftImage) {
      setDraftPreview('');
      return;
    }
    const url = URL.createObjectURL(draftImage);
    setDraftPreview(url);
    return () => URL.revokeObjectURL(url);
  }, [draftImage]);

  useEffect(() => {
    if (!ready || sharedOpened.current || threadOpen) return;
    const shared = new URLSearchParams(location.search).get('thread');
    const match = threads.find((item) => item.id === shared);
    if (match) {
      sharedOpened.current = true;
      void openThread(match);
    }
  }, [ready, threads, threadOpen]);

  function errorMessage(error: unknown, fallback: string) {
    return error instanceof Error ? error.message : fallback;
  }

  function notify(message: string) {
    clearTimeout(noticeTimer.current);
    setNotice(message);
    noticeTimer.current = setTimeout(() => {
      setNotice('');
    }, 4_000);
  }

  async function record(action: string, thread: string, topic?: Topic) {
    const next = [{ action, thread, topic, at: Date.now() }, ...activityRef.current].slice(0, 100);
    activityRef.current = next;
    setActivity(next);
    await saveSetting('activity', next);
  }

  async function updatePreferences(change: Partial<Preferences>) {
    if (change.peers !== undefined || change.onionOnly !== undefined) {
      networkRequests.current.abort();
      networkRequests.current = new AbortController();
      setConnected(0);
      setCatalog([]);
      setStatus('');
    }
    const next = { ...preferencesRef.current, ...change };
    preferencesRef.current = next;
    setPreferences(next);
    await saveSetting('preferences', next);
  }

  function navigate(next: Section) {
    setSection(next);
    setSearch('');
    setTopicFilter(undefined);
  }

  function selectTopic(value: Topic) {
    setSection('topics');
    setSearch('');
    setTopicFilter(value);
  }

  function keyboard(event: KeyboardEvent) {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
      event.preventDefault();
      searchInput.current?.focus();
    }
  }

  function evolvedRecord(signed: Signed, sample = false): RecordEntry {
    return { ...signed, local: true, sample };
  }

  async function remember(record: RecordEntry) {
    await saveEvents([record]);
    setEntries((previous) =>
      previous.some((entry) => entry.id === record.id) ? previous : [...previous, record],
    );
  }

  async function indexAll() {
    if (syncInProgress.current) return;
    syncInProgress.current = true;
    setSyncing(true);
    setStatus('');
    const signal = networkRequests.current.signal;
    try {
      const selection = activePeers;
      const result = await discover(selection, signal);
      if (signal.aborted) return;
      setCatalog(result.entries);
      setConnected(result.reachable.size);
      const sendable = entries.filter((entry) => entry.local && !entry.sample).sort(newer);
      const receipts = (await setting<Record<string, string[]>>('peer-receipts-v1')) ?? {};
      const sent = new Set<string>();
      let unaccepted = 0;
      for (const peer of selection) {
        if (!peer.publish || !result.reachable.has(peer.url)) continue;
        const receiptKey = peer.onion ? `onion:${peer.url}` : peer.url;
        const known = new Set(receipts[receiptKey] ?? []);
        const unsent = sendable.filter((entry) => !known.has(entry.id)).slice(0, 12);
        for (let i = 0; i < unsent.length; i += 3) {
          if (signal.aborted) return;
          await Promise.all(
            unsent.slice(i, i + 3).map(async (entry) => {
              if (await publish(entry, [peer], signal)) {
                known.add(entry.id);
                sent.add(entry.id);
              } else {
                unaccepted++;
              }
            }),
          );
        }
        receipts[receiptKey] = [...known];
      }
      await saveSetting('peer-receipts-v1', receipts);
      const known = new Set(entries.map((entry) => entry.id));
      const recent = result.entries.filter((entry) => entry.kind === 'post').slice(0, 36);
      const recentThreads = new Set(recent.map((entry) => entry.thread));
      const following = result.entries
        .filter(
          (entry) =>
            recentThreads.has(entry.thread) &&
            ['reaction', 'edit', 'tombstone', 'renew'].includes(entry.kind),
        )
        .slice(0, 80);
      const fresh = await downloadRecords(
        [...recent, ...following].filter((entry) => !known.has(entry.id)),
        selection,
        signal,
      );
      if (signal.aborted) return;
      await saveEvents(fresh);
      const updated = await loadEvents();
      if (signal.aborted) return;
      setEntries(updated);
      setStatus(
        result.reachable.size
          ? `${fresh.length} new · ${sent.size} shared${unaccepted ? ` · ${unaccepted} not accepted` : ''}`
          : preferences.onionOnly
            ? 'No onion gateways could reach their nodes.'
            : 'No configured nodes could be reached.',
      );
    } catch (error) {
      if (!signal.aborted) setStatus(errorMessage(error, 'Sync failed.'));
    } finally {
      syncInProgress.current = false;
      setSyncing(false);
    }
  }

  async function openThread(thread: ThreadView) {
    if (!key.current) return;
    openThreadId.current = thread.id;
    setThreadKey(thread.id);
    setOwnAuthor('');
    setComment('');
    setReporting(false);
    setActionError('');
    setThreadOpen(true);
    const signal = networkRequests.current.signal;
    const signing = await deriveKey(key.current, thread.nonce);
    if (openThreadId.current === thread.id) setOwnAuthor(publicKey(signing));
    await record('Opened thread', thread.id, thread.topic);
    const known = new Set(entries.map((entry) => entry.id));
    const records = await downloadRecords(
      catalog
        .filter((entry) => entry.thread === thread.id && entry.kind !== 'rules' && !known.has(entry.id))
        .slice(0, 100),
      activePeers,
      signal,
    );
    if (records.length && !signal.aborted) {
      await saveEvents(records);
      setEntries(await loadEvents());
    }
  }

  function startPost() {
    if (!ready) return;
    setTitle('');
    setBody('');
    setTopic(topicFilter ?? 'General');
    setDraftImage(undefined);
    setSensitive(false);
    setEditing(undefined);
    setActionError('');
    setCompose(true);
  }

  function beginEdit(thread: ThreadView, target: string, text: string) {
    setEditing({ thread, target });
    setTitle(target === thread.postId ? thread.title : '');
    setBody(text);
    setDraftImage(undefined);
    setActionError('');
    setCompose(true);
  }

  async function processImage(file: File) {
    setCompressing(true);
    setActionError('');
    try {
      setDraftImage(await compressImage(file));
    } catch (error) {
      setActionError(errorMessage(error, 'Image compression failed.'));
    } finally {
      setCompressing(false);
    }
  }

  async function savePost(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!key.current || busy || compressing) return;
    setBusy(true);
    setActionError('');
    try {
      if (editing) {
        const target = editing.thread;
        const signing = await deriveKey(key.current, target.nonce);
        const change = await signEvent(
          {
            v: 1,
            kind: 'edit',
            thread: target.id,
            author: publicKey(signing),
            at: Math.max(Date.now(), target.at),
            target: editing.target,
            text: body.trim(),
            ...(editing.target === target.postId ? { title: title.trim() } : {}),
          },
          signing,
        );
        if (!(await verifyEvent(change.raw))) throw new Error('Add valid text before saving.');
        await remember(evolvedRecord(change, target.sample));
        await record('Edited content', target.id, target.topic);
        notify('Edit saved.');
      } else {
        if (!title.trim() || (!body.trim() && !draftImage))
          throw new Error('Add a title and some text or an image.');
        const nonce = randomId();
        const signing = await deriveKey(key.current, nonce);
        const author = publicKey(signing);
        const thread = await threadId(author, nonce);
        const at = Date.now();
        let media: Attachment | undefined;
        if (draftImage) {
          const id = await digest(await draftImage.arrayBuffer());
          await saveMedia(id, draftImage);
          media = { id, bytes: draftImage.size, expires: at + 7 * DAY, sensitive };
        }
        const signed = await signEvent(
          {
            v: 1,
            kind: 'post',
            at,
            author,
            thread,
            nonce,
            title: title.trim(),
            text: body.trim(),
            topic,
            ...(media ? { media } : {}),
          },
          signing,
        );
        if (!(await verifyEvent(signed.raw))) throw new Error('The post is outside the content limits.');
        await remember(evolvedRecord(signed));
        await record('Started thread', thread, topic);
        navigate('feed');
        setSort('Latest');
        notify('Thread saved on this device.');
      }
      setCompose(false);
    } catch (error) {
      setActionError(errorMessage(error, 'Could not save post.'));
    } finally {
      setBusy(false);
    }
  }

  function liked(thread: ThreadView) {
    return entries
      .filter((entry) => entry.local && entry.body.thread === thread.id && entry.body.kind === 'reaction')
      .sort(newer)
      .at(-1)?.body as Extract<Payload, { kind: 'reaction' }> | undefined;
  }

  async function action(
    thread: ThreadView,
    fields:
      | Pick<Extract<Payload, { kind: 'comment' }>, 'kind' | 'text'>
      | Pick<Extract<Payload, { kind: 'reaction' }>, 'kind' | 'on'>
      | Pick<Extract<Payload, { kind: 'tombstone' }>, 'kind' | 'target'>
      | Pick<Extract<Payload, { kind: 'renew' }>, 'kind' | 'target' | 'media'>
      | Pick<Extract<Payload, { kind: 'report' }>, 'kind' | 'target' | 'reason'>,
  ) {
    if (!key.current || busy) return;
    setBusy(true);
    setActionError('');
    try {
      const signing = await deriveKey(key.current, thread.nonce);
      const author = publicKey(signing);
      if (fields.kind === 'reaction' && author === thread.author)
        throw new Error('You can upvote other authors’ threads.');
      const change = fields.kind === 'reaction' ? { ...fields, on: !thread.votes.includes(author) } : fields;
      const signed = await signEvent(
        { v: 1, thread: thread.id, author, at: Math.max(Date.now(), thread.at), ...change },
        signing,
      );
      if (!(await verifyEvent(signed.raw))) throw new Error('This action is outside the content limits.');
      await remember(evolvedRecord(signed, thread.sample));
      if (fields.kind === 'comment') setComment('');
      if (fields.kind === 'report') {
        setReporting(false);
        notify('Signed report saved.');
      }
      if (fields.kind === 'renew') notify('Media retention renewed.');
      const actions = {
        reaction: change.kind === 'reaction' && !change.on ? 'Removed upvote' : 'Upvoted thread',
        comment: 'Replied to thread',
        report: 'Reported thread',
        renew: 'Renewed media',
        tombstone: 'Removed content',
      };
      await record(actions[fields.kind], thread.id, thread.topic);
    } catch (error) {
      const message = errorMessage(error, 'Could not save this action.');
      setActionError(message);
      if (!threadOpen) notify(message);
    } finally {
      setBusy(false);
    }
  }

  async function renewMedia(thread: ThreadView, file?: File) {
    if (!thread.media) return;
    try {
      let cached = await readMedia(thread.media.id);
      if (file) {
        cached = await compressImage(file);
        if ((await digest(await cached.arrayBuffer())) !== thread.media.id)
          throw new Error('This image does not match the signed attachment.');
        await saveMedia(thread.media.id, cached);
      }
      if (!cached) throw new Error('The attachment is unavailable. Choose the original image to restore it.');
      const expires = Math.max(Date.now() + 7 * DAY, thread.media.expires + DAY);
      if (expires > Date.now() + 14 * DAY)
        throw new Error('This attachment already has its maximum retention window.');
      await action(thread, { kind: 'renew', target: thread.postId, media: { ...thread.media, expires } });
    } catch (error) {
      setActionError(errorMessage(error, 'Could not renew this attachment.'));
    }
  }

  async function copyThread(thread: ThreadView) {
    const url = new URL(location.href);
    url.searchParams.set('thread', thread.id);
    try {
      await navigator.clipboard.writeText(url.href);
      notify('Thread link copied.');
    } catch {
      notify('Could not copy the thread link.');
    }
  }

  async function addPeer(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setNodeError('');
    try {
      const onion = onionGateway;
      const url = onion ? onionGatewayUrl(nodeInput) : peerUrl(nodeInput);
      if (preferences.peers.some((peer) => peer.url === url))
        throw new Error('This node is already on your list.');
      if (preferences.peers.length >= 6) throw new Error('You can add up to six nodes.');
      const publish = allowPublish;
      setNodeInput('');
      setAllowPublish(false);
      setOnionGateway(false);
      await updatePreferences({ peers: [...preferences.peers, { url, publish, onion }] });
    } catch (error) {
      setNodeError(errorMessage(error, 'Enter a valid node endpoint.'));
    }
  }

  function openPreferences() {
    setWords(preferences.words.join(', '));
    setPrefsError('');
    setSettings(true);
  }

  async function importRules() {
    setPrefsError('');
    const signed = await verifyEvent(rulesText.trim());
    if (!signed || signed.body.kind !== 'rules') {
      setPrefsError('This moderation list has an invalid signature or format.');
      return;
    }
    const list = signed as Signed<Rules>;
    const equivalent = (entry: Signed<Rules>) =>
      entry.body.author === list.body.author && entry.body.topic === list.body.topic;
    if (preferences.lists.length >= 16 && !preferences.lists.some(equivalent)) {
      setPrefsError('Remove a list before importing another.');
      return;
    }
    if (preferences.lists.some((entry) => equivalent(entry) && entry.body.version >= list.body.version)) {
      setPrefsError('You already have this version or a newer one.');
      return;
    }
    await updatePreferences({ lists: [...preferences.lists.filter((entry) => !equivalent(entry)), list] });
    setRulesText('');
    notify('Moderation list enabled.');
  }

  async function makeRules() {
    if (!key.current) return;
    const signing = await deriveKey(key.current, ZERO, 'moderation');
    const signed = await signEvent(
      {
        v: 1,
        kind: 'rules',
        thread: ZERO,
        author: publicKey(signing),
        at: Date.now(),
        version: Date.now(),
        terms: preferences.words.slice(0, 32),
        blocked: preferences.blocked.slice(0, 64),
        ...(rulesTopic === 'All topics' ? {} : { topic: rulesTopic }),
      },
      signing,
    );
    setRulesText(signed.raw);
    notify('Your signed list is ready to copy.');
  }

  async function backup() {
    if (!key.current) return;
    setPrefsError('');
    try {
      const raw = await exportIdentity(key.current, passphrase);
      const href = URL.createObjectURL(new Blob([raw], { type: 'application/json' }));
      const anchor = document.createElement('a');
      anchor.href = href;
      anchor.download = 'anonchamed-identity.json';
      anchor.click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
      setPassphrase('');
      notify('Encrypted backup exported.');
    } catch (error) {
      setPrefsError(errorMessage(error, 'Backup failed.'));
    }
  }

  async function restore() {
    if (
      !backupFile ||
      !window.confirm(
        'Use this backup for your active identity? Export your current identity first if you need it later.',
      )
    )
      return;
    setPrefsError('');
    try {
      if (backupFile.size > 1024) throw new Error('Invalid identity backup.');
      key.current = await restoreIdentity(await backupFile.text(), passphrase);
      setBackupFile(undefined);
      setPassphrase('');
      setThreadOpen(false);
      notify('Identity restored.');
    } catch (error) {
      setPrefsError(errorMessage(error, 'Could not restore the identity.'));
    }
  }

  function time(at: number) {
    const minutes = Math.max(0, Math.floor((now - at) / 60_000));
    if (minutes < 1) return 'Just now';
    if (minutes < 60) return `${minutes}m ago`;
    if (minutes < 1440) return `${Math.floor(minutes / 60)}h ago`;
    return `${Math.floor(minutes / 1440)}d ago`;
  }

  function topicShade(value: Topic) {
    return value.toLowerCase().replace(' ', '-');
  }

  return (
    <>
      <div className="shell">
        <aside className="left-rail">
          <button className="brand" onClick={() => navigate('feed')} aria-label="Anonchamed home">
            <span className="brand-icon">
              <MessageSquare size={21} strokeWidth={2.6} />
            </span>
            <span>
              anonchamed<span className="brand-dot">.</span>
            </span>
          </button>
          <nav className="nav-group" aria-label="Browse">
            {routes.map((route) => (
              <button
                key={route.id}
                className={[section === route.id && 'active'].filter(Boolean).join(' ')}
                onClick={() => navigate(route.id)}
              >
                <route.icon size={18} strokeWidth={1.85} />
                <span>{route.title}</span>
              </button>
            ))}
          </nav>
          <nav className="nav-group secondary-nav" aria-label="Workspace">
            <button
              onClick={() => {
                setNodes(true);
                setNodeError('');
              }}
            >
              <Radio size={18} />
              <span>Network nodes</span>
            </button>
            <button onClick={openPreferences}>
              <Settings2 size={18} />
              <span>Preferences</span>
            </button>
          </nav>
          <div className="left-footer">
            <span className="identity-badge">
              <Fingerprint size={21} />
            </span>
            <div>
              <strong>Thread identity</strong>
              <small>{ready ? 'Stored on this device' : 'Preparing local storage'}</small>
            </div>
          </div>
        </aside>

        <div className="workspace">
          <header className="topbar">
            <button
              className="brand mobile-brand"
              onClick={() => navigate('feed')}
              aria-label="Anonchamed home"
            >
              <span className="brand-icon">
                <MessageSquare size={19} strokeWidth={2.6} />
              </span>
            </button>
            <label className="searchbox">
              <Search size={17} />
              <input
                ref={searchInput}
                value={search}
                onChange={(event) => {
                  setSearch(event.currentTarget.value);
                  if (section === 'activity') {
                    setSection('feed');
                    setTopicFilter(undefined);
                  }
                }}
                placeholder="Search threads…"
                aria-label="Search threads"
              />
              {search ? (
                <>
                  {' '}
                  <button
                    className="icon-button small-icon"
                    onClick={() => setSearch('')}
                    aria-label="Clear search"
                  >
                    <X size={14} />
                  </button>
                </>
              ) : (
                <>
                  {' '}
                  <kbd>Ctrl K</kbd>{' '}
                </>
              )}
            </label>
            <button
              className="connection"
              onClick={() => {
                setNodes(true);
                setNodeError('');
              }}
            >
              <span className={['status-dot', connected > 0 && 'connected'].filter(Boolean).join(' ')} />
              <span>
                {!online
                  ? 'Offline'
                  : connected
                    ? `${connected} node${connected === 1 ? '' : 's'} connected`
                    : 'Local mode'}
              </span>
            </button>
          </header>

          <div className="workspace-grid">
            <main id="main">
              <div className="page-intro">
                <div>
                  <div className="section-kicker">
                    <Compass size={14} /> {section === 'activity' ? 'On this device' : 'Community'}
                  </div>
                  <h1>
                    {section === 'activity'
                      ? 'My activity'
                      : section === 'local'
                        ? 'Local feed'
                        : section === 'topics'
                          ? (topicFilter ?? 'Explore topics')
                          : 'The commons'}
                  </h1>
                  <p>
                    {section === 'activity'
                      ? 'Your recent actions, stored privately on this device.'
                      : section === 'local'
                        ? 'Threads available from your local cache.'
                        : section === 'topics'
                          ? 'Find a conversation by topic.'
                          : 'A public forum with a different identity in every thread.'}
                  </p>
                </div>
                <button className="button primary intro-cta" disabled={!ready} onClick={startPost}>
                  <Plus size={18} /> New thread
                </button>
              </div>

              {section === 'activity' ? (
                <>
                  <div className="activity-list">
                    {activity.length ? (
                      activity.map((item) => {
                        const thread = threads.find((entry) => entry.id === item.thread);
                        return (
                          <button
                            key={item.at + item.thread + item.action}
                            className="activity-row"
                            disabled={!thread}
                            onClick={() => thread && openThread(thread)}
                          >
                            <Clock3 size={18} />
                            <span>
                              <strong>{item.action}</strong>
                              <small>{thread?.title ?? 'Thread unavailable'}</small>
                            </span>
                            <time>{time(item.at)}</time>
                          </button>
                        );
                      })
                    ) : (
                      <>
                        <div className="empty">
                          <Clock3 size={24} />
                          <strong>No activity yet</strong>
                          <p>Threads you open and actions you take will appear here.</p>
                        </div>
                      </>
                    )}
                  </div>
                </>
              ) : (
                <>
                  <div className="feed-bar">
                    <div className="feed-tabs" aria-label="Sort feed">
                      {sorts.map((tab) => (
                        <button
                          key={tab.name}
                          className={[sort === tab.name && 'active'].filter(Boolean).join(' ')}
                          aria-pressed={sort === tab.name}
                          onClick={() => setSort(tab.name)}
                        >
                          <tab.icon size={16} /> {tab.name}
                        </button>
                      ))}
                    </div>
                    <button
                      className="icon-button filters"
                      onClick={openPreferences}
                      aria-label="Feed filters"
                    >
                      <ListFilter size={19} />
                    </button>
                  </div>
                  {section === 'topics' && (
                    <>
                      <div className="mobile-topics">
                        <button
                          className={['chip', !topicFilter && 'active'].filter(Boolean).join(' ')}
                          onClick={() => setTopicFilter(undefined)}
                        >
                          All topics
                        </button>
                        {topics.map((value) => (
                          <button
                            key={value}
                            className={['chip', topicFilter === value && 'active'].filter(Boolean).join(' ')}
                            onClick={() => selectTopic(value)}
                          >
                            {value}
                          </button>
                        ))}
                      </div>
                    </>
                  )}
                  <section className="feed" aria-label="Threads">
                    {results.length ? (
                      results.map((thread) => (
                        <article key={thread.id} className="thread-card">
                          <header className="card-head">
                            <Avatar name={alias(thread.author)} shade={topicShade(thread.topic)} />
                            <div className="card-author">
                              <strong>{alias(thread.author)}</strong>
                              <span>
                                {time(thread.at)}
                                {thread.edited ? ' · Edited' : ''}
                              </span>
                            </div>
                            <button
                              className="topic-chip"
                              data-shade={topicShade(thread.topic)}
                              onClick={() => selectTopic(thread.topic)}
                            >
                              <Hash size={13} />
                              {thread.topic}
                            </button>
                          </header>
                          <button className="thread-heading" onClick={() => openThread(thread)}>
                            <h2>{thread.title}</h2>
                          </button>
                          {thread.text && (
                            <>
                              {' '}
                              <p className="thread-copy">{thread.text}</p>{' '}
                            </>
                          )}
                          <Media
                            thread={thread}
                            peers={activePeers}
                            networkSignal={networkRequests.current.signal}
                            hideSensitive={preferences.hideSensitive}
                            now={now}
                            compact
                          />
                          <footer className="thread-footer">
                            <div className="thread-actions">
                              <button
                                className={['action-button', liked(thread)?.on && 'liked']
                                  .filter(Boolean)
                                  .join(' ')}
                                aria-label={`Upvote ${thread.title}`}
                                aria-pressed={!!liked(thread)?.on}
                                disabled={busy}
                                onClick={() => action(thread, { kind: 'reaction', on: !liked(thread)?.on })}
                              >
                                <ThumbsUp size={16} /> <span>{thread.votes.length}</span>
                              </button>
                              <button
                                className="action-button"
                                onClick={() => openThread(thread)}
                                aria-label={`Open replies for ${thread.title}`}
                              >
                                <MessageSquare size={16} />{' '}
                                <span>
                                  {thread.replies.length} {thread.replies.length === 1 ? 'reply' : 'replies'}
                                </span>
                              </button>
                            </div>
                            {thread.sample && (
                              <>
                                {' '}
                                <span className="sample-label">Sample thread</span>{' '}
                              </>
                            )}
                          </footer>
                        </article>
                      ))
                    ) : (
                      <>
                        <div className="empty">
                          <MessageSquare size={24} />
                          <strong>
                            {!ready
                              ? 'Opening your local feed'
                              : search
                                ? 'No matching threads'
                                : 'No threads here yet'}
                          </strong>
                          <p>
                            {!ready
                              ? 'Preparing thread identities and cached posts.'
                              : search
                                ? 'Try a different keyword or clear your filters.'
                                : 'Start a thread or sync with a resource node.'}
                          </p>
                        </div>
                      </>
                    )}
                  </section>
                </>
              )}
            </main>

            <aside className="right-rail" aria-label="Explore and connect">
              <section className="side-panel">
                <div className="side-heading">
                  <Hash size={17} />
                  <h2>Explore topics</h2>
                </div>
                <div className="topic-list">
                  {topics.map((value) => (
                    <button
                      key={value}
                      className={[topicFilter === value && 'selected-topic'].filter(Boolean).join(' ')}
                      onClick={() => selectTopic(value)}
                    >
                      <span className="topic-icon" data-shade={topicShade(value)}>
                        <Hash size={15} />
                      </span>
                      <span className="topic-name">{value}</span>
                      <span className="topic-count">
                        {threads.filter((thread) => thread.topic === value).length}
                      </span>
                    </button>
                  ))}
                </div>
              </section>
              <section className="side-panel network-panel">
                <div className="side-heading">
                  <Radio size={18} />
                  <h2>Network nodes</h2>
                </div>
                <p>
                  {preferences.peers.length
                    ? 'Sync to check your configured nodes for new threads.'
                    : 'Connect a resource node to discover and share threads beyond this device.'}
                </p>
                <button
                  className="button outlined"
                  onClick={() => {
                    setNodes(true);
                    setNodeError('');
                  }}
                >
                  <Plus size={15} /> {preferences.peers.length ? 'Manage nodes' : 'Add a node'}
                </button>
              </section>
              <div className="rail-note">
                <ShieldCheck size={16} />
                <span>Your name is scoped to the thread. Feed preferences stay on this device.</span>
              </div>
            </aside>
          </div>
        </div>
      </div>

      <nav className="bottom-nav" aria-label="Mobile navigation">
        {routes.map((route) => (
          <button
            key={route.id}
            className={[section === route.id && 'active'].filter(Boolean).join(' ')}
            onClick={() => navigate(route.id)}
            aria-label={route.title}
          >
            <route.icon size={19} />
            <span>
              {route.id === 'feed'
                ? 'Feed'
                : route.id === 'topics'
                  ? 'Topics'
                  : route.id === 'local'
                    ? 'Local'
                    : 'Activity'}
            </span>
          </button>
        ))}
        <button onClick={openPreferences} aria-label="Preferences">
          <Settings2 size={19} />
          <span>Settings</span>
        </button>
      </nav>

      <Panel
        open={compose}
        onOpenChange={setCompose}
        title={editing ? 'Edit content' : 'New thread'}
        description="Signed with your identity for this thread."
      >
        <form className="form-stack" onSubmit={savePost}>
          {(!editing || editing.target === editing.thread.postId) && (
            <>
              <label>
                Title{' '}
                <input
                  className="field"
                  maxLength={100}
                  value={title}
                  onChange={(event) => {
                    setTitle(event.currentTarget.value);
                  }}
                  placeholder="Give the thread a title"
                  required
                />
              </label>
            </>
          )}
          {!editing && (
            <>
              <label>
                Topic{' '}
                <select
                  className="field"
                  value={topic}
                  onChange={(event) => {
                    setTopic(event.currentTarget.value as Topic);
                  }}
                >
                  {topics.map((value) => (
                    <option key={value}>{value}</option>
                  ))}
                </select>
              </label>
            </>
          )}
          <label>
            {editing && editing.target !== editing.thread.postId ? 'Reply' : 'Post'}{' '}
            <textarea
              className="field"
              rows={5}
              maxLength={1500}
              value={body}
              onChange={(event) => {
                setBody(event.currentTarget.value);
              }}
              placeholder="What’s on your mind?"
            />
          </label>
          {!editing && (
            <>
              <label className="file-button">
                <ImagePlus size={17} />
                {compressing ? 'Compressing image…' : 'Attach an image'}
                <input
                  type="file"
                  accept="image/jpeg,image/png,image/webp"
                  disabled={compressing}
                  onChange={(event) => {
                    const file = event.currentTarget.files?.[0];
                    if (file) void processImage(file);
                  }}
                />
              </label>
              {draftImage && (
                <>
                  <div className="draft-image">
                    <img src={draftPreview || undefined} alt="Compressed preview" />
                    <button
                      type="button"
                      aria-label="Remove attachment"
                      className="icon-button"
                      onClick={() => setDraftImage(undefined)}
                    >
                      <X size={18} />
                    </button>
                  </div>
                  <small className="muted">
                    WebP · {Math.round(draftImage.size / 1000)} KB · 7-day retention
                  </small>
                  <label className="checkbox">
                    <input
                      type="checkbox"
                      checked={sensitive}
                      onChange={(event) => {
                        setSensitive(event.currentTarget.checked);
                      }}
                    />{' '}
                    Mark as sensitive
                  </label>
                </>
              )}
            </>
          )}
          {actionError && (
            <>
              {' '}
              <p className="form-error" role="alert">
                {actionError}
              </p>{' '}
            </>
          )}
          <div className="form-end">
            <button type="button" className="button outlined" onClick={() => setCompose(false)}>
              Cancel
            </button>
            <button type="submit" className="button primary" disabled={busy || compressing || !ready}>
              {editing ? 'Save edit' : 'Post thread'}
            </button>
          </div>
        </form>
      </Panel>

      <Panel
        open={threadOpen}
        onOpenChange={setThreadOpen}
        title={selected?.title ?? 'Thread unavailable'}
        description={
          selected
            ? `${selected.topic} · ${time(selected.at)}`
            : 'This thread may have been moderated or removed.'
        }
        wide
      >
        {thread && (
          <>
            <div className="detail-author">
              <Avatar name={alias(thread.author)} shade={topicShade(thread.topic)} />
              <strong>{alias(thread.author)}</strong>
              <span className="op">OP</span>
              {thread.sample && (
                <>
                  {' '}
                  <span className="sample-label">Sample thread</span>{' '}
                </>
              )}
            </div>
            <p className="thread-copy detail-copy">{thread.text}</p>
            <Media
              thread={thread}
              peers={activePeers}
              networkSignal={networkRequests.current.signal}
              hideSensitive={preferences.hideSensitive}
              now={now}
            />
            <div className="detail-actions">
              <button
                className="button outlined"
                disabled={busy}
                onClick={() => action(thread, { kind: 'reaction', on: !liked(thread)?.on })}
              >
                <ThumbsUp size={16} /> {thread.votes.length}
              </button>
              <button className="button text-button" onClick={() => copyThread(thread)}>
                Copy link
              </button>
              <button className="button text-button" onClick={() => setReporting(!reporting)}>
                Report
              </button>
              <button
                className="button text-button"
                onClick={async () => {
                  await updatePreferences({ blocked: [...new Set([...preferences.blocked, thread.id])] });
                  setThreadOpen(false);
                  notify('Thread hidden on this device.');
                }}
              >
                Hide
              </button>
              {ownAuthor === thread.author && (
                <>
                  <button
                    className="button text-button"
                    onClick={() => beginEdit(thread, thread.postId, thread.text)}
                  >
                    Edit
                  </button>
                  <button
                    className="button text-button"
                    onClick={() => {
                      if (window.confirm('Publish a signed removal for this thread?'))
                        void action(thread, { kind: 'tombstone', target: thread.postId });
                    }}
                  >
                    Remove
                  </button>
                  {thread.media && (
                    <>
                      <button className="button text-button" onClick={() => renewMedia(thread)}>
                        Renew media
                      </button>
                      <label className="file-button compact-file">
                        Restore image
                        <input
                          type="file"
                          accept="image/jpeg,image/png,image/webp"
                          onChange={(event) => {
                            const file = event.currentTarget.files?.[0];
                            if (file) void renewMedia(thread, file);
                          }}
                        />
                      </label>
                    </>
                  )}
                </>
              )}
            </div>
            {reporting && (
              <>
                <div className="inline-fields">
                  <select
                    className="field"
                    value={reportType}
                    onChange={(event) => {
                      setReportType(
                        event.currentTarget.value as 'Spam' | 'Harassment' | 'Personal information',
                      );
                    }}
                    aria-label="Report reason"
                  >
                    <option>Spam</option>
                    <option>Harassment</option>
                    <option>Personal information</option>
                  </select>
                  <button
                    className="button outlined"
                    disabled={busy}
                    onClick={() =>
                      action(thread, { kind: 'report', target: thread.postId, reason: reportType })
                    }
                  >
                    Sign report
                  </button>
                </div>
              </>
            )}
            <section className="replies">
              <h3>
                {thread.replies.length} {thread.replies.length === 1 ? 'reply' : 'replies'}
              </h3>
              {thread.replies.map((reply) => (
                <div key={reply.id} className="reply">
                  <Avatar name={alias(reply.author)} shade={topicShade(thread.topic)} small />
                  <div>
                    <div className="reply-meta">
                      <strong>{alias(reply.author)}</strong>
                      {reply.author === thread.author && (
                        <>
                          {' '}
                          <span className="op">OP</span>{' '}
                        </>
                      )}
                      <time>
                        {time(reply.at)}
                        {reply.edited ? ' · Edited' : ''}
                      </time>
                    </div>
                    <p>{reply.text}</p>
                    {ownAuthor === reply.author && (
                      <>
                        <button
                          className="button text-button"
                          onClick={() => beginEdit(thread, reply.id, reply.text)}
                        >
                          Edit reply
                        </button>
                        <button
                          className="button text-button"
                          onClick={() => {
                            if (window.confirm('Publish a signed removal for this reply?'))
                              void action(thread, { kind: 'tombstone', target: reply.id });
                          }}
                        >
                          Remove reply
                        </button>
                      </>
                    )}
                  </div>
                </div>
              ))}
              <form
                className="form-stack"
                onSubmit={(event) => {
                  event.preventDefault();
                  if (comment.trim()) void action(thread, { kind: 'comment', text: comment.trim() });
                }}
              >
                <label>
                  Reply{' '}
                  {ownAuthor && (
                    <>
                      {' '}
                      <small className="muted">as {alias(ownAuthor)}</small>{' '}
                    </>
                  )}
                  <textarea
                    className="field"
                    rows={3}
                    maxLength={1500}
                    value={comment}
                    onChange={(event) => {
                      setComment(event.currentTarget.value);
                    }}
                    placeholder="Join the conversation…"
                    required
                  />
                </label>
                {actionError && (
                  <>
                    {' '}
                    <p className="form-error" role="alert">
                      {actionError}
                    </p>{' '}
                  </>
                )}
                <div className="form-end">
                  <button className="button primary" disabled={busy || !comment.trim()}>
                    Post reply
                  </button>
                </div>
              </form>
            </section>
          </>
        )}
      </Panel>

      <Panel
        open={nodes}
        onOpenChange={setNodes}
        title="Network nodes"
        description="Choose which independent nodes to read from and which may receive your posts."
      >
        <div className="form-stack">
          <label className="checkbox">
            <input
              type="checkbox"
              checked={preferences.onionOnly}
              onChange={(event) => updatePreferences({ onionOnly: event.currentTarget.checked })}
            />{' '}
            Use onion gateways only
          </label>
          {Boolean(preferences.onionOnly && !activePeers.length) && (
            <>
              <p>Add a local Tor onion gateway to sync in this mode.</p>
            </>
          )}
          {preferences.peers.map((peer) => (
            <div key={peer.url} className="peer-row">
              <div>
                <strong>{peer.url}</strong>
                <small>
                  {peer.onion ? 'Tor onion' : 'Direct'} · {peer.publish ? 'Read and publish' : 'Read only'}
                </small>
              </div>
              <button
                className="icon-button"
                aria-label={`Remove ${peer.url}`}
                onClick={() =>
                  updatePreferences({ peers: preferences.peers.filter((item) => item.url !== peer.url) })
                }
              >
                <Trash2 size={17} />
              </button>
            </div>
          ))}
          <form className="form-stack" onSubmit={addPeer}>
            <label>
              Endpoint{' '}
              <input
                className="field"
                type="url"
                placeholder="http://127.0.0.1:4111"
                value={nodeInput}
                onChange={(event) => {
                  setNodeInput(event.currentTarget.value);
                }}
                required
              />
            </label>
            <label className="checkbox">
              <input
                type="checkbox"
                checked={onionGateway}
                onChange={(event) => {
                  setOnionGateway(event.currentTarget.checked);
                }}
              />{' '}
              This endpoint is a local Tor onion gateway
            </label>
            <label className="checkbox">
              <input
                type="checkbox"
                checked={allowPublish}
                onChange={(event) => {
                  setAllowPublish(event.currentTarget.checked);
                }}
              />{' '}
              Allow publishing signed posts to this node
            </label>
            {nodeError && (
              <>
                {' '}
                <p className="form-error" role="alert">
                  {nodeError}
                </p>{' '}
              </>
            )}
            <div className="form-end">
              <button className="button outlined">
                <Plus size={16} /> Add node
              </button>
            </div>
          </form>
          <hr />
          <div className="form-end sync-row">
            <span aria-live="polite">{status}</span>
            <button className="button primary" disabled={syncing || !activePeers.length} onClick={indexAll}>
              <RefreshCw size={16} /> {syncing ? 'Syncing…' : 'Sync now'}
            </button>
          </div>
        </div>
      </Panel>

      <Panel
        open={settings}
        onOpenChange={setSettings}
        title="Preferences"
        description="Personalize your feed, select moderation rules, and manage your local identity."
      >
        <div className="form-stack">
          <section className="settings-section">
            <h3>Topics for you</h3>
            <div className="chips">
              {topics.map((value) => (
                <button
                  key={value}
                  className={['chip', preferences.topics.includes(value) && 'active']
                    .filter(Boolean)
                    .join(' ')}
                  aria-pressed={preferences.topics.includes(value)}
                  onClick={() =>
                    updatePreferences({
                      topics: preferences.topics.includes(value)
                        ? preferences.topics.filter((item) => item !== value)
                        : [...preferences.topics, value],
                    })
                  }
                >
                  {value}
                </button>
              ))}
            </div>
          </section>
          <section className="settings-section form-stack">
            <h3>Local moderation</h3>
            <label>
              Muted words{' '}
              <input
                className="field"
                placeholder="Separate words with commas"
                value={words}
                onChange={(event) => {
                  setWords(event.currentTarget.value);
                }}
              />
            </label>
            <div className="inline-fields">
              <label className="checkbox">
                <input
                  type="checkbox"
                  checked={preferences.hideSensitive}
                  onChange={(event) => updatePreferences({ hideSensitive: event.currentTarget.checked })}
                />{' '}
                Hide sensitive media
              </label>
              <button
                className="button outlined"
                onClick={async () => {
                  await updatePreferences({
                    words: words
                      .split(',')
                      .map((word) => word.trim())
                      .filter(Boolean)
                      .slice(0, 32)
                      .map((word) => word.slice(0, 80)),
                  });
                  notify('Filters saved.');
                }}
              >
                Save filters
              </button>
            </div>
            {Boolean(preferences.blocked.length) && (
              <>
                {' '}
                <button className="button text-button" onClick={() => updatePreferences({ blocked: [] })}>
                  Clear {preferences.blocked.length} hidden threads
                </button>{' '}
              </>
            )}
          </section>
          <section className="settings-section form-stack">
            <h3>Community lists</h3>
            {preferences.lists.map((list) => (
              <div key={list.id} className="peer-row">
                <div>
                  <strong>{alias(list.body.author)}</strong>
                  <small>{list.body.topic ?? 'All topics'}</small>
                </div>
                <button
                  className="icon-button"
                  aria-label="Remove moderation list"
                  onClick={() =>
                    updatePreferences({ lists: preferences.lists.filter((entry) => entry.id !== list.id) })
                  }
                >
                  <Trash2 size={17} />
                </button>
              </div>
            ))}
            <label>
              Signed list{' '}
              <textarea
                className="field"
                rows={2}
                maxLength={12288}
                placeholder="Paste a signed moderation list"
                value={rulesText}
                onChange={(event) => {
                  setRulesText(event.currentTarget.value);
                }}
              />
            </label>
            <div className="inline-fields">
              <button className="button outlined" disabled={!rulesText.trim()} onClick={importRules}>
                Enable list
              </button>
              <select
                className="field"
                value={rulesTopic}
                onChange={(event) => {
                  setRulesTopic(event.currentTarget.value as 'All topics' | Topic);
                }}
                aria-label="Topic scope"
              >
                <option>All topics</option>
                {topics.map((value) => (
                  <option key={value}>{value}</option>
                ))}
              </select>
              <button className="button text-button" onClick={makeRules}>
                Sign current filters
              </button>
            </div>
          </section>
          <section className="settings-section form-stack">
            <h3>Identity backup</h3>
            <label>
              Passphrase{' '}
              <input
                className="field"
                type="password"
                placeholder="At least 10 characters"
                value={passphrase}
                onChange={(event) => {
                  setPassphrase(event.currentTarget.value);
                }}
              />
            </label>
            <label>
              Backup file{' '}
              <input
                type="file"
                accept="application/json,.json"
                onChange={(event) => setBackupFile(event.currentTarget.files?.[0])}
              />
            </label>
            <div className="inline-fields">
              <button className="button outlined" disabled={!ready} onClick={backup}>
                Export encrypted backup
              </button>
              <button className="button text-button" disabled={!backupFile} onClick={restore}>
                Restore identity
              </button>
            </div>
          </section>
          {prefsError && (
            <>
              {' '}
              <p className="form-error" role="alert">
                {prefsError}
              </p>{' '}
            </>
          )}
        </div>
      </Panel>

      {notice && (
        <>
          {' '}
          <div className="toast" role="status">
            {notice}
          </div>{' '}
        </>
      )}
    </>
  );
}
