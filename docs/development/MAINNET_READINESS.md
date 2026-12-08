# Phase 9 mainnet readiness

**Decision: hold public release and real-value launch.** This is an internal audit brief for the development prototype. Each gate below requires evidence tied to the same release candidate. The project owner must record explicit approval before a real-value launch.

## Release gates

| Gate | Evidence available | Evidence required to close | Proposed reviewer |
| --- | --- | --- | --- |
| Independent security audit | Runtime 102, scoped Rust and web tests, local settlement and outage rehearsals | Pin a source revision and dependency lockfiles, give independent reviewers the exact build and test inputs, and obtain findings with remediation and independent retest. Resolve critical and high-severity findings before approval. | Independent runtime and application security reviewers |
| Economy and privileged operations | Held-balance accounting, cumulative payment vouchers, and a development storage verifier requiring Root | Approve allocation, issuance, fees, incentives, dispute handling, and privileged authority design. Test supply invariants, worst-case weights, and failure and abuse cases for the proposed launch configuration. | Runtime and economics reviewers |
| Privacy | Tor onion-only route, off-chain social records, separate wallet and resource keys, and transparent settlement | Independently assess what relays, hosts, and storage operators can observe. Review correlation, key separation, data retention and deletion behavior, and user-facing claims. Approve the scope of payment privacy separately. | Independent privacy reviewer |
| Validator operators and failure domains | Three physical PCs in a 2–1–1 layout. The chain continued when a one-validator PC went offline. | Rehearse four authorities on four independently controlled hosts with independent key custody. Power down each host in turn. Compare a newly finalized hash from survivors and verify the returning node catches up without changing earlier finalized hashes. Document shared networks and infrastructure. | Validator operators and release approver |
| Genesis and migration | Deterministic raw testnet genesis export | Review production authorities, initial balances and supply, chainspec identifiers, bootnodes, Wasm hash, Root governance, and key recovery. Verify independent exports and inspect the genesis block on a fresh private rehearsal. Rehearse runtime migrations with realistic state. | Runtime and operator reviewers |
| Software distribution | Unsigned development installer and native-runner packaging configuration | Verify target builds and installs. Require platform signing and approved release provenance. Exercise invalid signatures, mismatched versions, tampered artifacts, key rotation, compromised update response, and recovery. | Release signer and platform reviewers |
| Incident response | Draft [incident response runbook](INCIDENT_RESPONSE.md) | Assign roles and contacts and run a tabletop. Record a private rehearsal of containment, evidence collection, recovery, and authorized communications. | Incident lead and operators |
| Legal and operations | Prototype documents and test-only execution | Identify relevant jurisdictions and have qualified counsel and operators review token distribution, terms, privacy notices, moderation, applicable reporting obligations, and ongoing costs and responsibilities. | Qualified counsel and operator lead |
| Launch authorization | Pending project-owner decision | Record approval naming the reviewed revision, genesis and artifact hashes, launch window, assigned operators, and any accepted residual risk. | Project owner |

## Scope for independent review

| Component | Review focus | Starting evidence |
| --- | --- | --- |
| [Runtime](../../blockchain/runtime/src/lib.rs) and [ResourceEconomy](../../blockchain/pallets/resource-economy/src/lib.rs) | Origins and privileged calls, voucher domains, replay, escrow and supply invariants, verifier trust, storage migrations, and weights | [Economy model and reproduction](../economics/RESOURCE_ECONOMY.md) |
| [Resource node](../../crates/resource-node/) | Peer identity binding, hash verification, input and storage bounds, CPU and connection budgets, content availability, and abuse handling | [Resource network](RESOURCE_NETWORK.md) and [testnet evidence](../PROJECT_STATUS.md#phase-8--distributed-testnet) |
| [PWA](../../apps/web/) and Tor gateway | Content authenticity, local identity and receipts, route selection during errors, correlation and operator visibility, browser cache and replication behavior | [Privacy prototype](PRIVACY.md) and [social app](SOCIAL_APP.md) |
| [Tauri desktop](../../apps/node-desktop/) and [build workflow](../../.github/workflows/desktop-packaging.yml) | IPC permissions, local storage boundaries, loopback RPC, signing, update trust, package contents, and dependency provenance | [Desktop prototype](NODE_DESKTOP.md) |

Use the initial local Git baseline, or a reviewed successor, as the source revision for audit preparation. For the handoff, include all five dependency lockfiles, the toolchain, build commands, candidate artifact and genesis hashes, expected network topology, and redacted test evidence. Keep testnet keystores, private signing material, and personal logs out of the handoff. Supply reproduction steps and a way to record severity, affected versions, fix revision, and independent retest.

The local browser evidence uses Node.js 22.22.1, npm 11.12.1, Python 3.10.6, Chrome 158.0.8127.108, Playwright Core 1.65.2, and Tor 0.4.9.17 on Windows. Reproduce the static artifacts with `npm.cmd ci` and `npm.cmd run build` from `apps/web`. The tested static app uses shell version `2226da978dbaf18c7db47e48739969200e7d856e4dcb672fb8a2c14783979fd9` and its generated service worker has SHA-256 `ce793bd256918260982ca8ac4201fcf8ab1b8d9d08899f3bd77e78312d1e463d`. The existing debug resource-node executable used in the rehearsal has SHA-256 `f6faa92b7a41b1765a6a7f5449132119ecb5a2ce88217dfc4245d62daee66b9a`. [Windows build setup](WINDOWS_SETUP.md) · [Tor and Chrome reproduction](PRIVACY.md#react-browser-rehearsal)

### Current dependency review

On 2026-12-08, the pre-migration PWA scan reported nine affected package entries in `npm.cmd audit --json`, including critical entries for `vitest` and `tinypool` and a high entry for `@sveltejs/kit`. The production-only scan reported five entries. Counts include affected dependents.

The web migration removed SvelteKit from the PWA and upgraded Vitest to 5.1.2. Rerunning `npm.cmd audit --json` and `npm.cmd audit --omit=dev --json` on 2026-12-08 returned zero reported entries in each PWA scan. Type checks, seven tests, the static build, and browser verification passed. The desktop npm graph returned zero entries in its pre-migration scan. [Web framework decision](../decisions/ADR-0002-react-web-pwa.md)

The separate [Rust dependency audit](RUST_DEPENDENCY_AUDIT.md) pinned RustSec snapshot `b5747e8` against source revision `1546e3a` and checked the Windows and no-default-features Wasm dependency graphs. Updating Wasmtime to `36.0.24` cleared nine blockchain lockfile matches. Updating `serde_json` to `1.0.157` and `snow` to `0.9.7` cleared three more. The remaining 26 matches require disposition before promoting a release candidate. Retest affected components and record release flags, advisory applicability, and resolutions for the exact candidate.

The follow-up found 18 matches in each of the Windows x64, Linux x64, and macOS arm64 normal node graphs, plus two of those matches in the Wasm runtime graph. Hickory and zstd-safe updates require changes beyond the current SDK version ranges. Prioritize review of DNS, mDNS, WSS, and telemetry in the release configuration, then verify any parent dependency change with the existing raw chain spec. [Remaining exposure review](RUST_DEPENDENCY_AUDIT.md#remaining-blockchain-exposure-review)

### Local audit handoff

Use `git log -1 --format=%H -- blockchain/Cargo.lock` to locate the source snapshot containing the tested patch set. The existing node executable was compiled from the baseline workspace with the patched lockfile before that patch set was committed. Its version string is `0.0.0-1546e3a6a44`. Use artifact and lockfile hashes to identify the tested build. A future signed release needs its own build provenance and retest from an immutable revision.

| Artifact | SHA-256 |
| --- | --- |
| Windows blockchain release executable | `1b1c4fb43e9f8ba0cc3dea114a8ea37b3e6aaa07a3c5b6e0496758a10fff1abb` |
| Compressed runtime Wasm from that executable's built-in `local` genesis `:code` | `d008c4fccacd45a3ca4fbf6d366b8905124cc7f09394976a2998c4de34e63614` |
| Windows resource node debug executable | `f6faa92b7a41b1765a6a7f5449132119ecb5a2ce88217dfc4245d62daee66b9a` |
| PWA service worker | `ce793bd256918260982ca8ac4201fcf8ab1b8d9d08899f3bd77e78312d1e463d` |

Rehashing all 16 assets with the generated worker body and ordered asset list reproduced the PWA shell version above. The existing-genesis validator rehearsal used the saved raw local genesis with block hash `0xdcb8a6d0fccd908fc395909e7ac3ae6f28b4d0b5cd7a8077021392583c0cf0d6`. The new executable's built-in genesis is a distinct artifact. Both Windows executables reported `NotSigned` in Authenticode. Desktop installer binaries and production genesis are outside this snapshot.

| Lockfile | Git blob |
| --- | --- |
| `blockchain/Cargo.lock` | `467c53f4f6defa706b3971b71a539c62ac377723` |
| `crates/resource-node/Cargo.lock` | `4ead1a144ba9e3ea0bdb37b03088a276601ca1be` |
| `apps/node-desktop/src-tauri/Cargo.lock` | `2793c3970e7245ff9c109c462dc9f0306a19e471` |
| `apps/node-desktop/package-lock.json` | `4c0c171f50a0ef14b8d5b1bee14c48c0c648379c` |
| `apps/web/package-lock.json` | `5248628a4959c17838c56f93bf8900b96f200f43` |

Verify the blobs with `git ls-tree <snapshot> -- <lockfile>`. Check artifact hashes with `Get-FileHash -Algorithm SHA256`. Use the recorded [Windows build environment](WINDOWS_SETUP.md), [Tor rehearsal](PRIVACY.md#react-browser-rehearsal), [loopback finality test](TESTNET.md#reproduce-on-windows), and [scoped Rust audit](RUST_DEPENDENCY_AUDIT.md) to bring up a fresh audit workspace. Record each review finding with severity, affected artifact, disposition, and independent retest evidence. The handoff evidence is local and uses test data.

## Release and update acceptance

The desktop workflow currently packages development bundles with signing disabled. Before public distribution, verify installers under the target platform's signing requirements. If enabling Tauri updates, require a trusted public updater key and verify both the artifact signature and the signed version against release metadata. Keep signing keys separate from ordinary CI jobs and rehearse rotation and revocation. Exercise release recovery on signed staging builds. [Tauri updater](https://v2.tauri.app/plugin/updater/)

For the PWA, record the deployment revision and asset manifest and verify cache behavior when promoting known-good assets. For chain software, record both the node binary and runtime Wasm hashes. Test node deployment rollback separately from runtime migration recovery. Escalate any recovery affecting finalized chain state to governance.
