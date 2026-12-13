# ADR 0001 — Independent solochain

The project brief chooses an independent Polkadot SDK solochain with native balances. The blockchain handles consensus and settlement. Posts, comments, media, replication, and indexing belong to separate peer-to-peer services. Privacy-sensitive routing and payment authorization need their own protocols and review.

Start with the official template and keep Aura for block authoring and GRANDPA for finality. Aura schedules which configured authority can author in a slot. GRANDPA authorities vote to finalize a chain prefix. The node provides networking, storage, the transaction pool, and RPC. The Wasm runtime applies deterministic state transitions using FRAME pallets such as Balances and Transaction Payment. Chain specifications select genesis presets for funded accounts, initial authorities, and development sudo.

## Phase 1 baseline

- Template source is pinned to [620fd9445943d470a107232ed83d9fd842025277](https://github.com/paritytech/polkadot-sdk-solochain-template/tree/620fd9445943d470a107232ed83d9fd842025277).
- The template resolves published SDK crates through its committed `Cargo.lock`. Package VCS metadata for `sc-service 0.64.0`, `sc-network 0.62.0`, `frame-support 50.0.0`, and `substrate-wasm-builder 36.0.0` identifies [0ef46015315b7fb3579422d3ce0f20951dc36d7d](https://github.com/paritytech/polkadot-sdk/commit/0ef46015315b7fb3579422d3ce0f20951dc36d7d), the stable2611 version-bump commit. The [stable2611 tag](https://github.com/paritytech/polkadot-sdk/tree/polkadot-stable2611) resolves to a different commit. Preserve the registry lock and checksum verification with Cargo's `--locked` option.
- Rust `1.100.1-x86_64-pc-windows-msvc` is the pinned first build candidate. Upstream template CI uses stable Rust without an exact version pin. Verify compilation on the target host before recording support.

## License evidence

Rechecked on 2026-12-11 against the pinned upstream commit. The current `blockchain/LICENSE`, the initial Anonchamed commit `1546e3a`, and the upstream `LICENSE` share Git blob `cf1ab25da0349f84a3fdd40032f0ce99db813b8b`. The upstream text is the Unlicense. [Pinned upstream LICENSE](https://github.com/paritytech/polkadot-sdk-solochain-template/blob/620fd9445943d470a107232ed83d9fd842025277/LICENSE)

- Upstream `[workspace.package]` metadata declares `MIT-0`. Its node, runtime, and template pallet each explicitly declare `Unlicense` at package level. Cargo exposes those explicit values for the local packages. The local `pallet-resource-economy` also declares `Unlicense` and is absent from the upstream template. [Upstream workspace manifest](https://github.com/paritytech/polkadot-sdk-solochain-template/blob/620fd9445943d470a107232ed83d9fd842025277/Cargo.toml)
- Upstream `runtime/src/genesis_config_presets.rs` carries a Parity copyright notice and an `Apache-2.0` SPDX header. The local file preserves both. [Upstream genesis preset](https://github.com/paritytech/polkadot-sdk-solochain-template/blob/620fd9445943d470a107232ed83d9fd842025277/runtime/src/genesis_config_presets.rs)
- The local Windows-target Cargo metadata reports `sc-service` 0.64.0 and `sc-network` 0.62.0 as `GPL-3.0-or-later WITH Classpath-exception-2.0`, and `frame-support` 50.0.0 and `substrate-wasm-builder` 36.0.0 as `Apache-2.0`. The 1,141 package records include build and development dependencies. Their declarations alone do not establish the contents or redistribution terms of a release binary.

Reproduce the license blob comparison and read the local package metadata from the repository root:

```powershell
$upstream = Join-Path $env:TEMP ('anonchamed-template-' + [guid]::NewGuid())
git init --quiet $upstream
git -C $upstream fetch --quiet --depth=1 https://github.com/paritytech/polkadot-sdk-solochain-template.git 620fd9445943d470a107232ed83d9fd842025277
git -C $upstream rev-parse 'FETCH_HEAD:LICENSE'
git rev-parse '1546e3a:blockchain/LICENSE'
git hash-object --path=blockchain/LICENSE blockchain/LICENSE
cargo +1.100.1-x86_64-pc-windows-msvc metadata --offline --locked --manifest-path blockchain/Cargo.toml --filter-platform x86_64-pc-windows-msvc --format-version 1
```

Preserve the upstream license file and per-file notices. A public binary release still needs an inventory for the exact release targets and features, with the applicable dependency license texts, notices, and source obligations. A separate decision covers licensing of Anonchamed additions to the settlement node.
