<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import {
    Activity, ArrowDown, ArrowUp, ChevronRight, CircleHelp, Copy, Database, FileUp,
    HardDrive, LayoutDashboard, Network, Play, Radio, RefreshCw, Settings2, Square, Wallet,
  } from '@lucide/svelte';
  import { formatUnits, readChain, type ChainSnapshot } from './chain';

  type Settings = {
    listen: string; bootstrap: string[]; replicas: string[]; storageMib: number;
    downloadKib: number; uploadKib: number;
  };
  type Snapshot = {
    listen: string | null; peerId: string; nodeKey: string; peers: number;
    verifiedObjects: number; verifiedBytes: number; downloadedBytes: number; uploadedBytes: number;
  };
  type Dashboard = {
    settings: Settings; snapshot: Snapshot | null; phase: 'stopped' | 'starting' | 'running';
    error: string | null; dataDirectory: string;
  };
  const defaults: Settings = { listen: '/ip4/127.0.0.1/tcp/0', bootstrap: [], replicas: [], storageMib: 32, downloadKib: 1024, uploadKib: 512 };
  type Page = 'overview' | 'settings' | 'settlement';
  const pages = [
    { id: 'overview', icon: LayoutDashboard, label: 'Overview' },
    { id: 'settings', icon: Settings2, label: 'Node settings' },
    { id: 'settlement', icon: Wallet, label: 'Contracts & rewards' },
  ] as const;
  const subtitles = {
    overview: 'Monitor this device’s storage and peer-to-peer activity.',
    settings: 'Choose where this node listens and how much it can contribute.',
    settlement: 'Inspect finalized storage settlements and payment channels on a local chain.',
  };

  let page = $state<Page>('overview');
  let data = $state<Dashboard | null>(null);
  let draft = $state<Settings>({ ...defaults });
  let bootstrap = $state('');
  let replicas = $state('');
  let busy = $state(false);
  let message = $state('');
  let problem = $state('');
  let imported = $state('');
  let rpc = $state('ws://127.0.0.1:9944');
  let recordId = $state('');
  let recordKind = $state<'contract' | 'channel'>('contract');
  let chain = $state<ChainSnapshot | null>(null);
  let chainBusy = $state(false);
  let chainProblem = $state('');
  let searchedId = $state('');
  let searchedKind = $state<'contract' | 'channel'>('contract');
  let generation = 0;
  const snapshot = $derived(data?.snapshot);
  const options = $derived(data?.settings ?? defaults);
  const phase = $derived(data?.phase ?? 'stopped');
  const locked = $derived(busy || !data || phase !== 'stopped');
  const usage = $derived((snapshot?.verifiedBytes ?? 0) / (options.storageMib * 1024 * 1024));
  const reward = $derived(chain?.settlements.reduce((sum, row) => sum + BigInt(row.amount), 0n) ?? 0n);

  function loadDraft(settings: Settings) {
    draft = { ...settings };
    bootstrap = settings.bootstrap.join('\n');
    replicas = settings.replicas.join('\n');
  }

  onMount(() => {
    let active = true;
    let polling = false;
    async function refresh() {
      if (polling || busy) return;
      polling = true;
      const requestedAt = generation;
      try {
        const result = await invoke<Dashboard>('dashboard');
        if (!active || requestedAt !== generation) return;
        if (!data) loadDraft(result.settings);
        data = result;
      } catch (error) {
        if (active && !data) problem = text(error);
      } finally {
        polling = false;
      }
    }
    void refresh();
    const timer = setInterval(refresh, 1500);
    return () => { active = false; clearInterval(timer); };
  });

  const text = (error: unknown) => error instanceof Error ? error.message : String(error);
  const formatBytes = (bytes: number) => bytes >= 1024 ** 2 ? `${(bytes / 1024 ** 2).toFixed(2)} MiB`
    : bytes >= 1024 ? `${(bytes / 1024).toFixed(1)} KiB` : `${bytes} B`;
  const lines = (input: string) => input.split(/\r?\n/).map((line) => line.trim()).filter(Boolean);
  const shorten = (key: string) => key.length > 24 ? `${key.slice(0, 14)}…${key.slice(-8)}` : key;

  async function mutate(action: () => Promise<Dashboard>, success = '') {
    if (busy) return;
    generation++;
    busy = true;
    message = '';
    problem = '';
    try {
      data = await action();
      message = data.error ? '' : success;
    } catch (error) {
      problem = text(error);
    } finally {
      busy = false;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    if (locked) return;
    const settings: Settings = {
      ...$state.snapshot(draft),
      listen: draft.listen.trim(),
      bootstrap: lines(bootstrap),
      replicas: lines(replicas),
    };
    void mutate(async () => {
      const result = await invoke<Dashboard>('save_settings', { settings });
      loadDraft(result.settings);
      return result;
    }, 'Settings saved.');
  }

  async function importFile(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file || locked) return;
    imported = '';
    if (!file.size || file.size > 1024 * 1024) {
      problem = 'Choose a nonempty file of at most 1 MiB.';
      return;
    }
    await mutate(async () => {
      const [digest, result] = await invoke<[string, Dashboard]>('import_object', await file.arrayBuffer());
      imported = digest;
      return result;
    }, 'File verified and stored.');
  }

  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value);
      message = 'Copied to clipboard.';
    } catch {
      problem = 'Clipboard access is unavailable.';
    }
  }

  async function refreshChain(event: SubmitEvent) {
    event.preventDefault();
    if (!snapshot || chainBusy) return;
    searchedId = recordId.trim();
    searchedKind = recordKind;
    chainBusy = true;
    chainProblem = '';
    chain = null;
    try {
      chain = await readChain(rpc, snapshot.nodeKey, searchedId, searchedKind);
    } catch (error) {
      chainProblem = text(error);
    } finally {
      chainBusy = false;
    }
  }
</script>

<div class="app-shell">
  <aside class="sidebar">
    <div class="brand"><span class="brand-icon"><Network size={20} strokeWidth={2.1} /></span><span>Anonchamed<small>Resource console</small></span></div>
    <nav aria-label="Resource console">
      {#each pages as item}
        <button class:current={page === item.id} aria-current={page === item.id ? 'page' : undefined} onclick={() => { page = item.id; }}>
          <item.icon size={18} /> <span>{item.label}</span>
        </button>
      {/each}
    </nav>
    <div class="sidebar-footer">
      <div class="sidebar-state"><span class:online={phase === 'running'} class="dot"></span><span>{phase === 'running' ? 'Node running' : phase === 'starting' ? 'Starting node' : 'Node stopped'}</span></div>
    </div>
  </aside>

  <main>
    <header class="workspace-header"><div class="breadcrumb"><span>Resource console</span><ChevronRight size={14} /><strong>{pages.find((item) => item.id === page)?.label}</strong></div></header>
    <div class="workspace">
      <div class="title-row">
        <div><h1>{page === 'overview' ? 'Resource node' : pages.find((item) => item.id === page)?.label}</h1><p>{subtitles[page]}</p></div>
        {#if page === 'overview'}
          {#if phase === 'stopped'}
            <button class="primary" disabled={busy || !data} onclick={() => mutate(() => invoke('start_node'))}><Play size={16} fill="currentColor" /> Start node</button>
          {:else}
            <button class="secondary" disabled={busy} onclick={() => mutate(() => invoke('stop_node'), 'Node stopped safely.')}><Square size={15} /> Stop node</button>
          {/if}
        {/if}
      </div>
      {#if problem || data?.error}<div class="notice error" role="alert">{problem || data?.error}</div>{/if}
      {#if message}<div class="notice success" role="status">{message}</div>{/if}

      {#if page === 'overview'}
        <section class="panel status-panel" aria-label="Node status">
          <div class="status-icon"><Radio size={23} /></div>
          <div class="status-summary"><h2>{phase === 'running' ? 'Node is online' : phase === 'starting' ? 'Starting node' : 'Node is offline'}</h2>
            <p>{snapshot?.listen ? snapshot.listen : phase === 'starting' ? 'Waiting for the peer listener.' : 'Start the node when you’re ready to serve resources.'}</p>
          </div>
          <span class:running={phase === 'running'} class="state-tag"><span class="dot"></span>{phase === 'running' ? 'Running' : phase === 'starting' ? 'Starting' : 'Stopped'}</span>
        </section>

        <div class="metrics" aria-label="Resource metrics">
          <section class="panel metric"><div><HardDrive size={17} /> Verified storage</div><strong>{formatBytes(snapshot?.verifiedBytes ?? 0)}</strong>
            <progress value={usage} max="1" aria-label="Storage quota used"></progress><small>{options.storageMib} MiB allocation</small>
          </section>
          <section class="panel metric"><div><Database size={17} /> Verified objects</div><strong>{snapshot?.verifiedObjects ?? '—'}</strong><small>SHA-256 content checks</small></section>
          <section class="panel metric"><div><Network size={17} /> Connected peers</div><strong>{snapshot?.peers ?? '—'}</strong><small>Active P2P connections</small></section>
        </div>

        <div class="details">
          <section class="panel detail">
            <h2><Activity size={18} /> Session traffic</h2>
            <div class="detail-row"><div><span class="traffic-icon"><ArrowUp size={16} /></span><div>Uploaded<small>Limit {options.uploadKib.toLocaleString()} KiB/s</small></div></div><b>{formatBytes(snapshot?.uploadedBytes ?? 0)}</b></div>
            <div class="detail-row"><div><span class="traffic-icon"><ArrowDown size={16} /></span><div>Downloaded<small>Limit {options.downloadKib.toLocaleString()} KiB/s</small></div></div><b>{formatBytes(snapshot?.downloadedBytes ?? 0)}</b></div>
          </section>
          <section class="panel detail">
            <h2><FileUp size={18} /> Local resources</h2>
            <p>Import a file up to 1 MiB while the node is stopped. Peers can request its content by digest when the node runs.</p>
            <label class:disabled={locked} class="file-button"><FileUp size={15} /> Import file<input type="file" disabled={locked} onchange={importFile} /></label>
            {#if imported}<div class="mono-value"><code>{imported}</code><button class="icon-button" aria-label="Copy imported content digest" onclick={() => copy(imported)}><Copy size={15} /></button></div>{/if}
          </section>
        </div>

        <section class="panel detail identity">
          <h2><Network size={18} /> Resource identity</h2>
          <div><span>Peer ID</span><code title={snapshot?.peerId}>{snapshot ? shorten(snapshot.peerId) : '—'}</code>
            {#if snapshot}<button class="icon-button" aria-label="Copy peer ID" onclick={() => copy(snapshot.peerId)}><Copy size={15} /></button>{/if}
          </div>
          <div><span>Public node key</span><code title={snapshot?.nodeKey}>{snapshot ? shorten(snapshot.nodeKey) : '—'}</code>
            {#if snapshot}<button class="icon-button" aria-label="Copy public node key" onclick={() => copy(snapshot.nodeKey)}><Copy size={15} /></button>{/if}
          </div>
        </section>
      {:else if page === 'settings'}
        {#if phase !== 'stopped'}<div class="notice"><CircleHelp size={17} /> Stop the node from Overview to edit settings.</div>{/if}
        <form onsubmit={save} class="settings-form">
          <section class="panel detail">
            <h2><Network size={18} /> Peer network</h2>
            <fieldset disabled={locked}>
              <label>Listen multiaddress<input bind:value={draft.listen} required maxlength="160" spellcheck="false" /></label>
              <label>Bootstrap peers <small>One IP/TCP multiaddress with peer ID per line, up to 16.</small><textarea bind:value={bootstrap} spellcheck="false" rows="3" maxlength="4096"></textarea></label>
              <label>Replica content IDs <small>One SHA-256 digest per line, up to 32.</small><textarea bind:value={replicas} spellcheck="false" rows="3" maxlength="4096"></textarea></label>
            </fieldset>
          </section>
          <section class="panel detail">
            <h2><HardDrive size={18} /> Resource limits</h2>
            <fieldset class="limits" disabled={locked}>
              <label>Storage <span class="unit-field"><input type="number" required min="1" max="256" bind:value={draft.storageMib} /><span>MiB</span></span></label>
              <label>Upload <span class="unit-field"><input type="number" required min="16" max="65536" bind:value={draft.uploadKib} /><span>KiB/s</span></span></label>
              <label>Download <span class="unit-field"><input type="number" required min="16" max="65536" bind:value={draft.downloadKib} /><span>KiB/s</span></span></label>
            </fieldset>
            <p>The network limits cover this node’s P2P traffic. The store supports up to 256 objects of 1 MiB each.</p>
            <p class="path"><span>Data directory</span><code>{data?.dataDirectory ?? '—'}</code></p>
          </section>
          <div class="form-actions"><button class="primary" disabled={locked} type="submit">Save settings</button></div>
        </form>
      {:else}
        <form onsubmit={refreshChain} class="panel detail lookup">
          <h2><Wallet size={18} /> Local settlement chain</h2>
          <div class="lookup-fields">
            <label>RPC endpoint<input bind:value={rpc} required spellcheck="false" maxlength="40" /></label>
            <label>Record type<select bind:value={recordKind}><option value="contract">Storage contract</option><option value="channel">Payment channel</option></select></label>
            <label>Record ID <small>Optional</small><input bind:value={recordId} inputmode="numeric" maxlength="20" /></label>
            <button type="submit" class="primary" disabled={chainBusy || !snapshot}><RefreshCw size={15} /> {chainBusy ? 'Reading…' : 'Read chain'}</button>
          </div>
          {#if chainProblem}<p class="inline-error" role="alert">{chainProblem}</p>{/if}
        </form>
        {#if chain}
          <div class="chain-header"><strong>{chain.chain}</strong><span>Finalized block {chain.height.toLocaleString()} · {shorten(chain.genesis)}</span></div>
          {#if chain.owner}
            <div class="metrics settlement-metrics">
              <section class="panel metric"><div><Database size={17} /> Accepted contracts</div><strong>{chain.active}</strong><small>Finalized provider record</small></section>
              <section class="panel metric"><div><HardDrive size={17} /> Provider stake</div><strong>{formatUnits(chain.stake ?? '0', chain.decimals)} <small>{chain.unit}</small></strong><small>{shorten(chain.owner)}</small></section>
              <section class="panel metric"><div><Wallet size={17} /> Recent storage rewards</div><strong>{formatUnits(reward.toString(), chain.decimals)} <small>{chain.unit}</small></strong><small>Finalized blocks {chain.from}–{chain.height}</small></section>
            </div>
            {#if searchedId}
              <section class="panel detail record-detail">
                <h2>{searchedKind === 'contract' ? 'Storage contract' : 'Payment channel'} #{searchedId}</h2>
                {#if chain.contract}
                  <p><b>{chain.contract.state}</b> · {chain.contract.bytes} bytes · deadline block {chain.contract.deadline} · {formatUnits(chain.contract.price, chain.decimals)} {chain.unit}</p>
                  <div class="mono-value"><code>{chain.contract.content}</code><button class="icon-button" aria-label="Copy contracted content digest" onclick={() => copy(chain?.contract?.content ?? '')}><Copy size={15} /></button></div>
                {:else if chain.channel}
                  <p>Paid <b>{formatUnits(chain.channel.paid, chain.decimals)} {chain.unit}</b> of {formatUnits(chain.channel.deposit, chain.decimals)} {chain.unit} · expires at block {chain.channel.expiry}</p>
                {:else}<p>No matching active record for this provider at the finalized block.</p>{/if}
              </section>
            {/if}
            <section class="panel detail">
              <h2>Verified storage settlements</h2>
              {#if chain.settlements.length}
                <table><thead><tr><th>Contract</th><th>Finalized block</th><th>Paid</th></tr></thead>
                  <tbody>{#each chain.settlements as row}<tr><td>#{row.id}</td><td>{row.block}</td><td>{formatUnits(row.amount, chain.decimals)} {chain.unit}</td></tr>{/each}</tbody>
                </table>
              {:else}<p>No finalized storage settlements for this provider in the displayed block range.</p>{/if}
            </section>
          {:else}
            <div class="notice">This resource key has no registered provider on the selected chain.</div>
          {/if}
        {/if}
      {/if}
    </div>
  </main>
</div>
