# Social application development

The [web app](../../apps/web/package.json) is a static React and Vite PWA with a local IndexedDB feed. It works from its cached shell after the first successful load on a secure origin. The Tailwind theme uses React components, Radix Dialog, and Lucide icons. The app can read and write local threads without a service, account login, or blockchain transaction.

## Run on Windows

From the repository root, build or test the UI:

```powershell
Set-Location .\apps\web
npm.cmd ci
npm.cmd run check
npm.cmd test
npm.cmd run build
npm.cmd run preview -- --port 4173 --strictPort
```

The preview origin is `http://127.0.0.1:4173`. Use Node.js 22.12+ on the 22.x line, Node.js 24, or Node.js 26 and later. The deployable static files are in `apps/web/build/`. For a hot-reload development run, use `npm.cmd run dev -- --port 5173 --strictPort`. Verify offline behavior by opening the production preview online, waiting for the service worker to control the tab, then reloading with networking disabled.

When upgrading from SvelteKit, deploy to the same HTTPS origin and app path. Existing threads, attachments, preferences, and identity remain in the browser store. If a tab is still running the previous version after deployment, close all tabs or installed PWA windows for the app and reopen it once online. [Framework decision](../decisions/ADR-0002-react-web-pwa.md)

### Optional index providers

Build the native resource node using the [resource network commands](RESOURCE_NETWORK.md). From the repository root, start separate nodes with distinct stores and gateway ports:

```powershell
$binary = (Resolve-Path .\crates\resource-node\target\debug\resource-node.exe).Path
$store = Join-Path $env:TEMP ('anonchamed-social-node-' + [guid]::NewGuid().ToString('N'))
& $binary --data-dir $store serve --http-listen 127.0.0.1:4111 --web-origin http://127.0.0.1:4173
```

Use port 4112 and a different store in another terminal. Change the exact allowed origin to port 5173 when using the dev server. Add the two node URLs under **Network nodes** in the app. Enable publishing on the endpoints you choose and run **Sync now**. A node stores accepted objects in the resource content store and advertises their hashes to the native P2P network. Operators can use existing bootstrap and replication flags with the gateway enabled. The gateway binds only to loopback. Peers that expose an index beyond loopback need their own reviewed HTTPS ingress and policies.

The gateway serves bounded metadata from `GET /v1/index` and bytes by SHA-256 from `GET /v1/objects/{id}`. Publishing uses `POST /v1/objects` with an exact allowed origin and a bounded octet-stream body. `--deny-word` keeps matching signed text out of the operator's index and content serving. Browser clients merge independent inventories, verify record bytes against their SHA-256 IDs and Ed25519 signatures, and fetch thread replies when opened. Sync works on bounded batches, with per-endpoint receipts for locally authored records. To resend the local queue to a fresh store, use a fresh endpoint URL.

## Identities and content

The browser generates a random device seed and stores it in an AES-GCM vault with a non-extractable device key. An encrypted export wraps the seed with AES-GCM and PBKDF2-SHA-256 using 600,000 iterations and a random salt. Import replaces the active local identity after the backup decrypts. The backup carries the signing identity. Threads, media, preferences, and activity are stored separately in IndexedDB.

For a new thread, a random nonce and domain-separated HKDF derive an Ed25519 signing seed. The thread ID binds that nonce to the first author's public key. A participant derives a different key for each thread, and replies from its original author retain the OP marker. Signed owner actions can edit text, renew matching media, or publish a tombstone. A tombstone suppresses content in clients that have applied it. Already stored bytes can still exist elsewhere. The browser sends neither a wallet nor the device seed in a social record.

The app uses signed records for posts, replies, upvotes, reports, and the moderation actions. A reaction contributes at most one active vote per thread key. For You uses device-local activity and chosen topics. Latest uses signed timestamps. Trending uses locally observed reactions and replies with age decay. Topics and Local expose topic-filtered and cached content. Independent sources can have different inventories. The local store and feed limits can omit some valid records.

## Media and moderation

A worker accepts JPEG, PNG, and still WebP inputs up to 8 MiB. It checks source dimensions before decoding, redraws with orientation applied, and encodes a metadata-free WebP with a 1,280-pixel longest edge. The worker targets 150 KB with a 300 KB upper bound. The digest covers the re-encoded bytes, and remote images are shown only after byte length, hash, format, and dimensions are checked. Image display uses local Blob URLs. The bundled image appears on a labeled sample thread.

Signed attachments have a seven-day development window. A locally observed popularity rule can add one day. An author can renew matching media or re-import a matching original. Clients show an expired or unavailable state while retaining post text. These are availability and presentation rules. The prototype can retain copies past expiry, including on resource nodes.

Moderation operates at the protocol, node, community, and device layers. The protocol applies signatures, hashes, schemas, and size limits. Nodes can decline content with local terms. A client can enable versioned signed lists scoped to a topic or all topics, hide threads by ID or keyword, and require a click before showing sensitive images. A signed report is a separate record that does not take action on its own.

This phase runs on directly reachable configured nodes. Those nodes can observe network addresses and request timing. Source reliability, automatic publication beyond configured endpoints, production spam defenses, paid retention and indexing, and storage-contract moderation remain open. Anonymous routing and private settlement belong to Phase 6.

## Sample image

[Blue-hour station](../../apps/web/static/blue-hour-station.webp) was generated with the built-in ImageGen tool and encoded to WebP for the static application. The prompt was:

> Use case: photorealistic-natural. Asset type: wide lead image for an example urban photography thread in a dark anonymous forum. A candid 35mm documentary photograph of a quiet elevated metro station at blue hour, looking up toward a deep violet city sky and a lit concrete overpass from a wet street. A few amber station lamps, one subtle lime-green neon accent, reflective pavement, steel stair leading out of frame, no close-up people. Wide horizontal landscape 3:2, with strong diagonal structural lines and vivid colors. Realistic grain and lighting, contemporary street photography. No recognizable text, logos, watermarks, banners or added typography.
