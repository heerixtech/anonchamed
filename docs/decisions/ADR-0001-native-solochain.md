# ADR 0001 — Independent solochain

The project brief chooses an independent Polkadot SDK solochain with native balances. The blockchain handles consensus and settlement. Posts, comments, media, replication, and indexing belong to separate peer-to-peer services. Privacy-sensitive routing and payment authorization need their own protocols and review.

Start with the official template and keep Aura for block authoring and GRANDPA for finality. Aura schedules which configured authority can author in a slot. GRANDPA authorities vote to finalize a chain prefix. The node provides networking, storage, the transaction pool, and RPC. The Wasm runtime applies deterministic state transitions using FRAME pallets such as Balances and Transaction Payment. Chain specifications select genesis presets for funded accounts, initial authorities, and development sudo.

## Phase 1 baseline

- Template source is pinned to [620fd9445943d470a107232ed83d9fd842025277](https://github.com/paritytech/polkadot-sdk-solochain-template/tree/620fd9445943d470a107232ed83d9fd842025277).
- The template resolves published SDK crates through its committed `Cargo.lock`. Package VCS metadata for `sc-service 0.64.0`, `sc-network 0.62.0`, `frame-support 50.0.0`, and `substrate-wasm-builder 36.0.0` identifies [0ef46015315b7fb3579422d3ce0f20951dc36d7d](https://github.com/paritytech/polkadot-sdk/commit/0ef46015315b7fb3579422d3ce0f20951dc36d7d), the stable2611 version-bump commit. The [stable2611 tag](https://github.com/paritytech/polkadot-sdk/tree/polkadot-stable2611) resolves to a different commit. Preserve the registry lock and checksum verification with Cargo's `--locked` option.
- Rust `1.100.1-x86_64-pc-windows-msvc` is the pinned first build candidate. Upstream template CI uses stable Rust without an exact version pin. Verify compilation on the target host before recording support.

## License evidence

The template root LICENSE and each member package declare Unlicense. The workspace package metadata lists MIT-0, and some source files, including the genesis presets, carry Apache-2.0 headers. Published SDK packages have their own licenses. For example, the inspected FRAME and Wasm builder crates use Apache-2.0, and the inspected SDK client crates declare GPL-3.0-or-later with the Classpath exception. Preserve upstream files, license headers, and notices during import. Review the resolved dependency licenses and distribution obligations before packaging a public release.
