# Project status

## Phase 0 — Environment and architecture audit

On 2026-12-07 the workspace contained the project brief and had no Git metadata or application source. The audit checked tool resolution, standard installation locations, Visual Studio components, Windows version, memory, and disk. It inspected the pinned template manifests, lockfile, genesis presets, CI, and published crate sources. See the [Windows findings](development/WINDOWS_SETUP.md) and [decision record](decisions/ADR-0001-native-solochain.md).

The audit and documentation are complete. The project owner authorized continuation to Phase 1.

## Initial layout

Keep the root brief, README, agent instructions, and docs. In Phase 1, import the pinned template into `blockchain/`, keeping its `Cargo.toml`, `Cargo.lock`, `node/`, `runtime/`, `pallets/`, and applicable upstream license files. Add other workspace areas as their first implementation needs them.

## Phase 1 — Blockchain foundation

Git was initialized on `main`. The official template was imported into `blockchain/` at the revision in the [decision record](decisions/ADR-0001-native-solochain.md). The imported `Cargo.lock` matched upstream Git blob `760c32cc4fc7bf1a31ccd5713f1859c97d15148b`.

Locked Cargo metadata resolved 1,140 packages for the Windows MSVC target, and the lockfile hash stayed the same. The resolved graph enabled RocksDB with Snappy and static linking, litep2p with WebRTC, and vendored OpenSSL through litep2p's WebRTC dependencies.

### Build results

Native Windows verification passed on 2026-12-07 using the pinned MSVC Rust toolchain. Both the native linker and standalone Wasm smoke checks passed. The command `cargo +1.100.1-x86_64-pc-windows-msvc build --locked --release -p solochain-template-node -j 2` then completed in 42 minutes 23 seconds, reusing artifacts from the first attempt. It produced a 70,610,944-byte Windows executable and the 390,943-byte compressed runtime Wasm. The `target` directory contained 8.08 GiB of apparent file sizes. C: free space was 179.61 GiB before setup and 158.62 GiB after the build, including tool installations and caches. Peak memory usage was not measured.

The first attempt failed because the portable LLVM extraction omitted `libclang.lib`. Adding the matching import library fixed `clang-sys`. The final build emitted non-fatal warnings about Git metadata without an initial commit, missing OpenSSL debug symbols, old lint spellings, and future compatibility of `proc-macro-error2`.

### Local chain results

The exported development spec was named `Development` with ID `dev`. The metadata payload contained 45,178 bytes. Best height advanced from 1 to at least 2, and the finalized height advanced from 0 to 2.

| Item | Observed value |
| --- | --- |
| Dev genesis hash | `0x6c24e3722844018d2ef3a4e0ab8d6d5c7b52dfa1be966bb1a1169984c8447e45` |
| Finalized transfer block | `0x8c0cecb4289bf7803d3c9683ff73a24c3fc3808f4c5df24e0264fc1fce37142c` |
| State root of that block | `0x18198f87ddfb05a4169e6aebc0801f95267a30de71ee022c0e6e778cfd39b74e` |
| Transfer hash | `0x558d2c3b6424b6b975a820e6a75410d0d2da3bfca9f5a23736f015b711057f09` |
| Transfer amount | 1,000,000,000,000 base units (1 UNIT) |
| Estimated and actual fee | 765,520,147 base units |
| Alice free balance | 1,152,921,504,606,846,976 → 1,152,920,503,841,326,829 base units |
| Bob free balance | 1,152,921,504,606,846,976 → 1,152,922,504,606,846,976 base units |

The finalized transaction emitted `system.ExtrinsicSuccess`, `balances.Transfer`, and `transactionPayment.TransactionFeePaid`. The balance changes matched the observed amount and fee.

### Two-validator results

Alice and Bob each reported one peer, the same local-chain genesis hash, and the same finalized hash at height 1. During Bob's shutdown, Alice's best height reached 5 and finalized height stayed at 1. Bob restarted with the same data and network key, retained his peer ID, and caught up. Both nodes agreed on finalized block 5, hash `0xa6d96f75d02a1b6f1b22ea85dadb564eef9dfc831b2ab0e3fadcc3d7daea980e`.

The pinned CLI uses `export-chain-spec`. Local validators required pre-generated network identity files. Prometheus was disabled for the test to avoid contention on its default port. See the [reproduction commands](development/BUILD_AND_RUN.md).

Phase 1 is complete. Evidence covers the local development chain and a two-validator restart on this Windows host.

## Phase 2 — FRAME foundations

Completed on 2026-12-07. The Template pallet now increments a separate `u32` counter for each signing account, emits an event on success, and returns a typed overflow error. Its existing storage and call indexes remain compatible. The runtime reports spec version 101 with the same signed transaction format. Both built-in chain specs advertise the development currency and its display precision. The runtime exposes named development denomination, genesis endowment, existential deposit, and byte-fee parameters. See the [FRAME guide and validator selection review](development/FRAME_FOUNDATIONS.md).

| Check | Result |
| --- | --- |
| `cargo test --locked --release -p pallet-template --features runtime-benchmarks -j 2` | 10 passed, including signed-origin enforcement, account isolation, overflow without writes, the original dispatchables, and the benchmark scenario. |
| `cargo build --locked --release -p solochain-template-node -j 2` | Passed on native Windows with the pinned toolchain in 5 minutes 1 second. Compressed runtime Wasm was 392,311 bytes. |
| [Local node integration test](../blockchain/tests/phase2-counter.mjs) | Alice's counter advanced from 0 to 2 and Bob's from 0 to 1. All three calls emitted the expected finalized event. Each estimated and paid fee was 740,885,108 base units. The test also verified runtime metadata, the one-base-unit byte fee, and the original Template call indexes and storage. |
| Development and local chain spec exports | Both exposed UNIT, 12 decimal places, and SS58 prefix 42. |
| Custom chain spec load | A fresh chain reported display symbol DUNIT and a genesis free balance of 2,000,000,000,000 base units for Alice. This exercised display metadata and initial allocation from JSON. |
| Working tree checks | Modified Rust sources passed the scoped rustfmt check, the Node.js integration script passed its syntax check, and the upstream `Cargo.lock` blob still matched. |

The benchmark scenario was tested without measuring production weight. The runtime build emitted non-fatal warnings about an artifact timestamp, Git metadata without an initial commit, and OpenSSL debug symbols. Validator selection and staking were evaluated as design options. The genesis authority model still supplies the local validator set.

## Phase 3 — Resource network foundation

Completed on 2026-12-07. The standalone Rust resource node supports manual file import, SHA-256 content addressing, libp2p provider discovery, bounded content transfer, persistent local caching, and operator-selected replica pulls. It uses a separate lockfile and leaves the blockchain lockfile at its upstream revision. See the [design, defaults, and native Windows commands](development/RESOURCE_NETWORK.md).

| Check | Observed result |
| --- | --- |
| `cargo fmt --all -- --check` and `cargo build --locked -j 2` | Passed with Rust 1.100.1 MSVC on Windows. The resource node executable exposes `add`, `serve`, and `fetch`. |
| `cargo test --locked -j 2` | Three unit tests and one integration test passed. Tests cover oversized and truncated protocol responses, mismatched digests, byte and object quotas, duplicate storage, a locked store, and persistence across reopen. |
| Loopback discovery, disconnection, and recovery | A reader bootstrapped through an empty intermediary, discovered the source, and received identical bytes. A fresh fetch timed out while the source was offline. Both restarted nodes retained their peer IDs. The replica caught up after the source returned, and a new reader retrieved the replica after the source stopped again. A reader also replayed its local copy with the serving nodes stopped. |
| `cargo test --locked -j 2 --test replication` | Independent rerun passed in 10.21 seconds. |

Offline lockfile resolution initially failed because the only cached matching `pin-project-lite` entry was yanked. Online resolution created a separate resource-node lockfile, and subsequent build and test commands used `--locked`. The exercised topology used loopback TCP on one Windows host. The file-based prototype is bounded and rebuilt by scanning on startup. It implements configured replica pulls. Database indexing, public-network deployment, and automatic replica placement remain future work.

## Phase 4 — Resource economy

Implemented the ResourceEconomy pallet at index 8 in runtime version 102, along with resource-node commands for signed registration and peer-bound direct retrieval. A dedicated balance hold backs each provider stake, storage escrow, or channel liability. Storage settlement uses a trusted development verifier. [Lifecycle, public-IP evaluation, issuance model, and reproduction](economics/RESOURCE_ECONOMY.md)

| Check | Observed result |
| --- | --- |
| Locked Windows release build | The Solochain node and runtime Wasm built with Rust 1.100.1 MSVC in 4 minutes 37 seconds. The lockfile added the local pallet and its workspace linkage. Existing registry package resolutions were retained. |
| ResourceEconomy pallet tests | Eight passed. Tests include wallet-bound registration and exit replay protection, stake tiers, expiry and refunds, atomic escrow failures, trusted attestation, supply conservation within the pallet, and cumulative voucher replay and cross-chain rejection. |
| Resource-node tests | Three unit tests and the loopback integration test passed. The live peer-bound check succeeded, a wrong peer key was rejected, and an offline source failed verification even with a cached copy and another reachable replica. |
| Development chain and resource-node integration | An unstaked provider accepted contract 0. The verifier retrieved a 47-byte fixture from the registered peer, and the chain transferred 5 UNIT from escrow. On channel 1 the provider redeemed 0.3 UNIT and then a cumulative 0.7 UNIT. The second redeem paid 0.4 UNIT, and replay of the first voucher was rejected. |
| Phase 2 regression check on runtime 102 | Alice's original counter reached 2 and Bob's reached 1. The extrinsics finalized with the same observed fee of 740,885,108 base units each. |

The initial resource-node compile exposed a slice inference error in bootstrap parsing. Explicitly collecting into a vector corrected it. ResourceEconomy weights are estimates for development. Public-IP eligibility and issuance have design models only. The implemented proof exercises point-in-time retrieval with a trusted verifier.

## Phase 5 — Social application

Completed on 2026-12-07 as a native Windows development prototype. The SvelteKit static output provides a local-first feed with thread-scoped Ed25519 identities, posts and replies, reactions, activity history, signed author actions, compressed WebP attachments, retention states, and community and device moderation. Independently operated resource-node gateways expose signed content and index metadata. The blockchain workspace and its resolved dependencies were not modified in this phase. [Run and design notes](development/SOCIAL_APP.md)

| Check | Observed result |
| --- | --- |
| Static web build | `npm run check` reported zero errors and warnings. Five Vitest tests passed, and the static adapter wrote the build and service worker. |
| Native resource node | `cargo test --locked -j 2` passed four unit tests and the P2P integration test. Tests cover signed objects and operator policy in addition to the existing discovery, transfer, replication, and recovery checks. A first rebuild was blocked by a running gateway executable on Windows. Stopping the owned test gateway resolved the file lock. |
| Authoring and media | The browser created a signed post, compressed a fixture to a 1,356-byte WebP, and saved a reply showing the same author and OP marker. The gateway returned the same content digest and compressed byte length. |
| Independent indexes and moderation | Two gateways on separate stores supplied independently signed records that appeared in one feed. The browser recorded an upvote and installed a signed community list. The gateway rejected an invalid signature and operator-denied text with 422 and rejected a foreign write origin with 403. |
| Receipt tracking | The browser shared three local records to its configured publisher. A second sync reported zero uploads and both indexes reachable. |
| Responsive and offline | The app was checked at desktop and 390px viewport widths. With browser network emulation offline, a reload restored the local thread and its attachment. |

This phase introduced operator-configured direct endpoints. Paid indexing, paid retention, and storage-contract moderation are open.

## Phase 6 — Anonymous communication and private payments

Implemented an opt-in Tor v3 onion route for social reads and writes on 2026-12-07. The local bridge uses an explicit SOCKS5 connection to Tor for one operator-configured onion service. The PWA offers onion-only mode for index sync, record retrieval, attachments, and publishing. The gateway and PWA reject unsupported structured wallet and receipt fields in signed social objects. Tor v3 and I2P were compared. Private payments were evaluated against the existing transparent channel, Privacy Pass authorization tokens, and Orchard-style shielded settlement. [Design, configuration, threat analysis, and reproduction](development/PRIVACY.md)

| Check | Observed result |
| --- | --- |
| Native `cargo build`, locked `cargo test`, and `cargo fmt --all -- --check` | Passed on Windows MSVC. Four unit tests and the existing P2P integration test passed. |
| Isolated Tor integration | Tor 0.4.9.17 built a client-side rendezvous circuit with at least three distinct relays. The client consensus listed no exit relays. The bridge accepted a signed post, returned its SHA-256 ID, served identical bytes, and listed that ID in the index. It rejected a signed record containing a wallet field, unauthorized origins, and out-of-scope requests. Stopping Tor caused the bridge to fail while the backend served the original content directly. |
| Static PWA verification | Seven Vitest tests passed, including wallet and social signature separation, structured payment metadata rejection, and fail-closed selection after a route marker mismatch. Svelte reported zero errors and warnings, and the static PWA and service worker built successfully. |
| Chrome and Tor end to end | Chrome received a signed fixture and published a new signed post through a separate eight-relay test network. Network observation showed zero requests to the configured direct endpoint. The PWA restored onion-only mode after reload. |
| Blockchain workspace | The lockfile blob remained `d3f67d9070a1dd75d7bfcd1a94f79a2866ae792a`. Native settlement remains transparent. |

The initial HTTP connector rejected the SOCKS address scheme. Using Hyper's explicit SOCKS5 connector resolved the problem. The loopback topology exercised the protocol on a single host. Social objects are readable by their resource operators. Independent relay operation and production anonymity remain unverified.

## Phase 7 — Desktop resource node

Implemented a Tauri 2 operator app on 2026-12-07. It embeds the Rust resource node, persists operator settings, imports and verifies content, and applies separate aggregate upload and download limits on its P2P TCP streams. A local WebSocket RPC supplies finalized provider, contract, channel, and recent settlement data. [Operator workflow, limits, and build commands](development/NODE_DESKTOP.md)

| Check | Observed result |
| --- | --- |
| Resource node tests | Six unit tests and the existing libp2p integration passed with the locked MSVC build. The new tests cover shared rate budgets, digest verification, store lock ownership, and identity preservation across restart. |
| Tor regression | The separate Tor gateway still published and retrieved signed objects through an isolated rendezvous circuit. Stopping Tor still failed closed. |
| Desktop UI and runtime | The Windows WebView imported a 44-byte fixture with the expected SHA-256 digest, saved and restored the 64 KiB/s upload cap, and started and stopped the node. Two concurrent verified 100 KiB reads completed in 5.22 seconds. The UI reported 207.4 KiB of uploaded TCP data, including protocol overhead and the smaller verification transfer. Closing the window with the node running released the listener and store lock. |
| Local development settlement | A verifier retrieved the 44-byte content directly from the desktop node. The chain finalized a 5 UNIT storage payout, which appeared in the native rewards panel. The native contract panel showed the open channel's 2 UNIT deposit, and a separate finalized RPC read verified the accepted storage contract. |
| Windows packaging | Tauri built an unsigned x64 NSIS development installer. The packaged application binary launched with the installed WebView2 runtime. |
| Linux and macOS packaging | Tauri configurations and the native-runner workflow cover Linux x64 DEB and AppImage plus macOS arm64 and Intel DMG builds. These targets were configured locally. Their builds and installation remain unverified. |

The first Windows WebView chain read timed out while the Polkadot API initialized its Wasm signing backend. Disabling that initialization for the read-only console resolved the timeout. The blockchain lockfile blob remained `d3f67d9070a1dd75d7bfcd1a94f79a2866ae792a`.

## Phase 8 — Distributed testnet

Local preflight exercised on 2026-12-08. The harness uses separate validator and resource node processes, disposable state, and a configurable loopback link cut. The Windows host was available for local execution. A deployment across independently operated machines is pending. [Reproduction and distributed acceptance](development/TESTNET.md)

| Check | Observed result |
| --- | --- |
| Consensus partition and churn | In two runs, both local validator processes remained alive with zero connected peers throughout an 18-second observation window. Finality stayed at block 4 while best heights advanced from 6/6 to 7/8 or 8/7. After links were restored, both agreed at finalized block 6 in 3.62–4.16 seconds. After restarting Bob with the same data and P2P key, both agreed on finalized block 7. |
| Storage availability and churn | Fresh readers verified the 1 MiB payload in 0.17–0.22 seconds with both resource peers running and in 4.16–6.16 seconds with only the replica available. The all-providers-down fetch timed out without an output file. Restarting the replica preserved its peer identity and restored the identical object in 0.16–0.17 seconds. |
| Resource samples | In the combined run, a 12.80-second connected validator sample measured 0.078 and 0.109 CPU seconds and working sets of 102.5 and 110.8 MiB. A separate 0.98-second sample around three fresh resource reads measured 0.125 and 0.047 CPU seconds and working sets of 17.1 and 15.9 MiB for the source and replica. These are loopback samples. |
| Resource proof and economic abuse | The live development chain rejected a registration proof submitted by the wrong wallet, an unauthorized verifier origin, an incorrect attestation challenge, a changed voucher amount, and a replayed voucher. The failed attestation preserved the contract and the changed voucher left the channel unpaid. A valid retrieval paid 5 UNIT. Two valid cumulative vouchers paid 0.7 UNIT in total. |
| Boundary and regression checks | Eight pallet tests, six resource unit tests, one P2P integration test, and seven PWA tests passed. Safe RPC rejected the peer-administration request on both validators. The Tor loopback harness reconfirmed a rendezvous circuit with at least three distinct relays, signed content retrieval, and failure without direct fallback after Tor stopped. |

The partition control initially allowed a peer connection to return with both links disabled. The harness now disables discovery of alternative private addresses and checks the disconnected condition once per second. Operator independence, sustained workloads, shared verifier accountability, and public-network anonymity remain open. The runbook defines the separate multi-host acceptance checks.

### Multi-host preparation

Added a chain-spec builder that accepts operator public keys, separates authority and funded wallet keys, and rejects known development identities. The native Windows binary produced identical raw genesis bytes when the same validator entries were reordered. Four validators using freshly generated Aura, GRANDPA, and P2P identities on one Windows host agreed on finalized block 2. After one validator stopped, the remaining three agreed on finalized block 3. The report comparator rejected a conflicting block hash and a repeated peer ID. The [operator runbook](development/TESTNET.md#distributed-acceptance) now documents constructing and hashing the shared genesis, deploying each validator, and comparing finalized block reports. Independent hosts and operator-supplied public keys are still needed for the distributed acceptance run.

The [resource failover probe](development/TESTNET.md#probe-resource-failover-from-a-separate-reader) produced all four stage reports in a Windows loopback rehearsal. Fifteen fresh readers verified the same 1 MiB object directly against the source in 2.125–2.234 seconds per attempt. A reader verified the named replica after the source stopped, timed out when both nodes were down, and verified the same replica identity after restart. An intentionally wrong public node key failed the outage check and produced no report. The latency includes reader startup and reflects this host only.

### Windows–WSL2 resource failover

On 2026-12-08, the native Linux resource node built in Ubuntu 24.04 on WSL2 with Rust 1.100.1 and `cargo build --locked -j 4`. A portable Zig linker provided the guest C toolchain. The build used a guest directory under `/var/tmp` after the initial directory under `/tmp` disappeared between launches. The linker adapter normalized the target argument emitted by the C build dependency. Neither project lockfile changed.

The Linux replica pulled the 1 MiB fixture from the Windows MSVC source over the private WSL virtual interface. Direct Windows TCP access to the guest interface timed out, so the Windows reader used WSL's existing localhost forwarding to reach the replica. The three initial reads took 2.140–2.157 seconds. With the Windows source stopped, the reader verified the fixture from the Linux replica in 2.157 seconds. With both nodes stopped, it timed out after 10.047 seconds. Restarting the Linux replica on the same port and store preserved its P2P identity and restored retrieval in 2.140 seconds. The [WSL rehearsal instructions](development/TESTNET.md#windows-and-wsl2-rehearsal) describe both connection paths. This tests two OS environments on one physical machine. Validator operation and resource availability on independent physical hosts remain pending.

#### WSL2 load and restart

The [load harness](development/TESTNET.md#load-and-restart-the-wsl2-replica) ran two passes from Windows to a dedicated WSL2 replica using fresh reader stores and one 1 MiB fixture. Both passes completed their steady windows without timeouts. The table records the final pass.

| Concurrent readers | Verified reads | Payload throughput | p95 retrieval | Guest CPU time | Guest peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: |
| 4 | 44 in 23.84 s | 1.845 MiB/s | 2.187 s | 2.84 s | 22.9 MiB |
| 8 | 84 in 24.14 s | 3.480 MiB/s | 2.266 s | 4.64 s | 25.9 MiB |

At the service cut, eight readers were outstanding and the guest reported one established connection. All eight timed out. The restart preserved the P2P identity and all eight fresh readers verified the fixture within 2.687 seconds of starting the restart step. This timing begins after the interrupted cohort finished. The guest loopback interface counted 46,950,662 bytes in each direction during the four-reader window and 89,294,562 during the eight-reader window. Those counters cover the whole interface and include framing. The results characterize short loads on one physical host.

#### Physical LAN rehearsal preparation

Prepared a portable Windows x64 source kit for the operator-provided Windows 11 host. The kit contains the existing MSVC resource executable, a launcher bound to the designated private IPv4 address on TCP 44111, and the synthetic 1 MiB fixture. The archive passed ZIP integrity checks and the extracted launcher imported the expected SHA-256 fixture on the development PC.

The operator started the source on the second Windows PC. The development PC reached its TCP port and pulled the expected 1 MiB SHA-256 object into a fresh replica store over the LAN. A separate fresh reader on the development PC retrieved and verified that object from the running replica.

On 2026-12-08, the operator confirmed the source PC was powered off. Its TCP port was unavailable from the development PC. Three fresh reader stores independently fetched the fixture from the named replica and verified its SHA-256 and byte count in 2.125–2.187 seconds. This completes the two-PC source outage rehearsal. The replica and reader shared the development PC, and validator finality across independent hosts remains open.

For the two-PC validator rehearsal, prepared two fresh local validator identities and a portable key collector for the second PC. The packaged collector ran twice against a disposable Windows profile and exported the same two public Aura, GRANDPA, and peer identities on both runs. Rehearsal secrets are stored separately from the exported public manifest. [Two-PC finality procedure](development/TESTNET.md#two-pc-validator-finality-rehearsal)

The second PC supplied its two public identities. The builder accepted four distinct authority pairs and P2P identities, exported a shared raw genesis, and packaged it with the two remote launchers. Windows rejected the initial P2P ports because they were in an excluded range. Both local validators then bound private LAN TCP ports 30331 and 30332. Their safe loopback RPC reported the same genesis hash and the expected peer identities.

Once the operator started the two remote validators, both remote P2P ports were reachable. Each local validator reported three peers and agreed on finalized block 13 and its hash. The safe RPC rejected the peer-detail method. The power-off observation began while the nodes still had quorum.

After the operator powered off the second PC, both remote P2P ports became unreachable. Each local validator retained one peer. Both kept the same finalized block and hash at height 27 throughout a 26.22-second observation window while their best height increased from 29 to 31. A follow-up after the observation window still found both local validators finalized at height 27.

After the operator restarted both validators on the second PC, each local validator reported three peers again. The recovery monitor observed agreement on finalized block 61. A later safe RPC check confirmed that both local validators agreed on block 66 (`0x8054ad4a44491ec7082c38e60f5f9110544d0714e0af48438404ecba7a415848`) and retained the same finalized hash at block 27. The test demonstrates quorum loss and recovery with four authorities split across two physical PCs. Continuity during a physical host outage with one authority per host and independent operator control remain unverified.

Prepared a three-PC continuity rehearsal with two validators on the development PC and one on each additional PC. A portable Windows x64 key collector for the third PC passed two runs on a disposable profile and exported the same public identity on both runs. The rehearsal uses a separate genesis and chain database.

The third PC supplied a Windows 11 host address and public validator identity. The coordinator generated the separate `testnet-three-pc-finality` raw genesis from four distinct authorities and verified the genesis bytes in both activation archives. Two local validators bound the assigned private LAN ports, and their loopback RPCs reported the expected peer IDs and the same genesis hash. With both additional PCs online, each local validator reported three peers and both agreed on finalized block 21.

With the third PC powered off, the second PC's P2P port remained reachable and each local validator reported two peers. Over 25.09 seconds after the first confirmed disconnect sample, the common finalized height advanced from 26 to 30. Both local RPCs returned the same hash at block 30 and still agreed on the original finalized hash at block 26. This verifies finality continuity with three of four authorities remaining in the 2–1–1 layout. Powering off the development PC would remove two authorities.

After PC3 restarted, both remote P2P ports were reachable and each local validator again reported three peers. Both local validators preserved the outage block 30 and agreed on finalized block 43 with hash `0xf6c7a1ea7a3872f389029e5e4a67d3b195958d6a699a32952f153d57334a1107`. The operator's PC3 loopback RPC report showed finalized height 95, matched the block 43 hash, and reported the same P2P identity assigned before shutdown. This completes the three-PC continuity and rejoin rehearsal. Independent operator control and survival of an outage on a host with two authorities remain outside this result.

## Phase 9 — Mainnet readiness

Started internal preparation on 2026-12-08. The [readiness brief](development/MAINNET_READINESS.md) records release gates, scope for independent review, existing evidence, and work still open. The [incident response draft](development/INCIDENT_RESPONSE.md) describes roles, evidence, containment, resumption criteria, and tabletop acceptance. No candidate source revision is pinned because the local Git repository has no committed HEAD.

The pre-migration npm checks reported nine affected PWA package entries in the full graph and five with development dependencies omitted. Two critical entries were in the test dependency graph, and one high entry for SvelteKit appeared in both scans. The desktop npm graph reported zero entries. Runtime 102 still requires Root for storage attestations, and the desktop workflow still builds unsigned packages. The release gates require independent reviews, a separate production genesis and operator rehearsal, verified release signing, and explicit owner authorization.

On 2026-12-08 the owner approved migrating `apps/web` to React 19 with Vite. On Windows with Node.js 22.22.1, `npm.cmd run check`, `npm.cmd test` (seven tests), and `npm.cmd run build` passed. Both PWA npm audit scans reported zero entries after removing SvelteKit and updating Vitest to 5.1.2.

Chrome verified a same-origin upgrade from SvelteKit with an active service worker, preserving a local thread and its signing identity. Two browser contexts used a native loopback resource node to exchange signed posts, edited replies, and WebP attachments. Chrome verified an offline reload with cached content and the shared thread link, dialog focus restoration, signing and importing a moderation list, exporting an encrypted identity backup, and mobile composition at 390 px. The onion-only check used a local gateway stub with an invalid route marker and observed zero direct requests. It did not exercise a live Tor circuit in this migration. [Decision and upgrade notes](decisions/ADR-0002-react-web-pwa.md)

On 2026-12-08 the React production build passed the Chrome rehearsal on a private Tor v3 network with eight non-exit relays on one Windows host. The Tor control interface confirmed a built onion rendezvous circuit with at least three distinct relays. Two fresh Chrome profiles exchanged a signed thread, rendered its WebP attachment, and exchanged a signed reply. Stopping the Tor client and subsequently stopping the gateway each made sync fail. Browser request observation recorded zero requests to the configured direct endpoint while a separate HTTP check confirmed the same backend still served its index. The test exercised a private loopback topology. Public-network behavior and independent relay operation remain unverified. [Reproduction](development/PRIVACY.md#react-browser-rehearsal)

The initial local Git baseline captures the project source and five dependency lockfiles. The [audit brief](development/MAINNET_READINESS.md) records the browser test toolchain and the hashes of the tested web shell and existing resource-node binary. Independent audit and public release approval are pending.

On 2026-12-08, Cargo Audit 0.22.2 scanned the three Rust lockfiles at source revision `1546e3a` using RustSec snapshot `b5747e8`. It reported 38 blockchain, 21 resource-node, and 21 desktop lockfile vulnerability matches. The Windows dependency graphs contained 30, one, and one of those matches respectively. Wasmtime in the blockchain executor is the first remediation priority, followed by the blockchain JSON and Noise dependencies. Build-specific applicability, remediation, and release binary inspection remain open. [Findings and reproduction](development/RUST_DEPENDENCY_AUDIT.md)

The Wasmtime `36.0.24` patch cleared nine matches in the blockchain lockfile retest, leaving 29. The locked Windows MSVC release build and the runtime counter test passed. Two patched validators passed the loopback partition and restart rehearsal. On the original raw genesis, the old and patched executables also finalized after a partition and restart. The built-in `local` chain spec from the patched executable produced different Wasm bytes under `:code`. Existing testnets should keep their established raw chain spec and stores. Blockchain JSON and Noise remain the next patch candidates. [Wasmtime retest](development/RUST_DEPENDENCY_AUDIT.md#wasmtime-patch-retest)

The blockchain `serde_json 1.0.157` and `snow 0.9.7` patches cleared three more matches, leaving 26. The Windows release build, three finalized counter transactions, and loopback finality tests passed. The mixed-version pair used `litep2p` on the Wasmtime-only binary and `libp2p` on the new binary. The pair retained the original raw genesis and finalized height 8 after partition recovery and restart. [JSON and Noise retest](development/RUST_DEPENDENCY_AUDIT.md#blockchain-json-and-noise-patch-retest)

The remaining RustSec review resolved the Windows x64, Linux x64, and macOS arm64 node dependency graphs on one workstation. Each contained 18 of the remaining 26 matches. The Wasm runtime graph contained two. Cargo rejected the lockfile-only Hickory and zstd-safe patch candidates because the released SDK dependency ranges exclude them. The next remediation decision is an upstream-compatible transport update or targeted backport, followed by build and interoperability verification. [Exposure and version constraints](development/RUST_DEPENDENCY_AUDIT.md#remaining-blockchain-exposure-review)

The latest released SDK network crate and the inspected upstream SDK revision still use the legacy libp2p line. The private profile now has a repeatable loopback test with explicit litep2p and saved raw genesis. Two validators held at finalized block 4 while disconnected, recovered to 7, and advanced to 8 after a restart. The legacy transport finding remains open for release. [Transport evaluation](development/RUST_DEPENDENCY_AUDIT.md#transport-update-and-backport-evaluation)

The cryptographic review traced the locked RustCrypto dependencies to the SDK's native ECDSA signing, transaction signature verification, and conditional WebRTC certificate generation. Cargo rejected direct upgrades for crypto-bigint 0.5.5 and Curve25519 4.1.3 under the current SDK constraints. On Windows loopback, a disposable ECDSA account signed a counter increment that finalized under runtime 102. The cryptographic advisory entries remain tracked. [Call paths and reproduction](development/RUST_DEPENDENCY_AUDIT.md#cryptographic-dependency-review)

The local audit handoff records the patch snapshot, all five lockfile blobs, the tested artifact hashes, and the saved test genesis identity. The binary scan recovered partial dependency metadata and matched 16 advisories on the blockchain executable and one on the resource executable. The PWA's 16 assets reproduced its recorded shell hash. Independent audit, artifact signing, and public release approval remain pending. [Local handoff](development/MAINNET_READINESS.md#local-audit-handoff)
