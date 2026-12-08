# Rust dependency audit

Audit date: 2026-12-08 (Asia/Jakarta). Source revision: `1546e3a6a44a886839803c83f31cafd714cf411e`. Cargo Audit 0.22.2 (Windows MSVC) used the [RustSec database at `b5747e8`](https://github.com/RustSec/advisory-db/tree/b5747e8b3a855e37e7667a550df07110e553de13). The database contained 1,627 advisories.

| Component | Locked packages | Vulnerability matches | Matches in the Windows graph | Unmaintained warnings | Unsound warnings |
| --- | ---: | ---: | ---: | ---: | ---: |
| Blockchain | 1,249 | 38 | 30 | 13 | 13 |
| Resource node | 374 | 21 | 1 | 2 | 2 |
| Desktop | 624 | 21 | 1 | 3 | 2 |

A match is an advisory against a specific crate version. The 38 distinct crate/version/advisory rows across these lockfiles represent 37 distinct vulnerability IDs. Windows counts come from Cargo's dependency graph for `x86_64-pc-windows-msvc` on stable Rust 1.100.1, with normal, build, and dev edges. The blockchain node's normal dependency graph also contained 30 matches. Its runtime graph for `wasm32v1-none --no-default-features` contained four matches across `crypto-bigint 0.5.5`, `curve25519-dalek 4.1.3`, and `serde_json 1.0.154`. Graph membership establishes a dependency path. Advisory prerequisites, build flags, enabled network services, and call paths determine deployment exposure. The graphs cover the specified Windows and Wasm configurations. Release binary inspection and macOS/Linux feature resolution remain open.

## Remediation order

1. **Blockchain Wasm executor.** The Windows node resolves `wasmtime 36.0.23` through `sc-executor-wasmtime 0.48.0`. Two associated Cranelift advisories have a CVSS v3.1 score of 9.8. Evaluate the compatible 36.x fix from `36.0.24`, then run the executor and runtime tests and check the resulting Wasm/genesis and private finality. The graph alone does not establish that an external peer can supply arbitrary Wasm to the validator. [RUSTSEC-2026-0634](https://rustsec.org/advisories/RUSTSEC-2026-0634.html) · [RUSTSEC-2026-0637](https://rustsec.org/advisories/RUSTSEC-2026-0637.html)
2. **Blockchain JSON and Noise.** The Windows node resolves `serde_json 1.0.154` and `snow 0.9.6`. Evaluate `serde_json 1.0.157` or later and a patched compatible `snow 0.9.x` release from `0.9.7`. Test RPC and JSON consumers, networking, and validator reconnection. The resource node and desktop Windows graphs already resolve `serde_json 1.0.157` and `snow 0.9.7`. [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) · [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) · [RUSTSEC-2026-0626](https://rustsec.org/advisories/RUSTSEC-2026-0626.html)
3. **Cryptographic build options.** The single Windows graph match in resource node and desktop is `curve25519-dalek 4.1.3`. The advisory requires a nightly build with the affected AVX-512 backend on that release line. The checked baseline uses stable Rust. Blockchain also resolves `5.0.0`, whose conditions differ. Check the release CPU flags and backend for both versions and identify compatible upgrades with the SDK and Ed25519 owners. Review where the blockchain uses `crypto-bigint 0.5.5` with secrets before choosing a compatible fix. [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) · [RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)
4. **Remaining blockchain transitive packages.** Trace which node configurations use `hickory-proto` and `hickory-resolver 0.24.4`, especially DNSSEC features. Several entries provide no patched range. Evaluate the compatible SDK dependency path, including `zstd-safe 6.0.6` through `sp-maybe-compressed-blob`, and the trust-store dependency `webpki-roots 0.25.4`. Keep lockfile-only matches tracked for each target that will ship. [RUSTSEC-2026-0491](https://rustsec.org/advisories/RUSTSEC-2026-0491.html) · [RUSTSEC-2026-0514](https://rustsec.org/advisories/RUSTSEC-2026-0514.html) · [RUSTSEC-2026-0403](https://rustsec.org/advisories/RUSTSEC-2026-0403.html) · [RUSTSEC-2026-0381](https://rustsec.org/advisories/RUSTSEC-2026-0381.html)

## Reproduction

### Wasmtime patch retest

On 2026-12-08, the blockchain lockfile resolved Wasmtime from `36.0.23` to `36.0.24`, with the matching Cranelift, Pulley, Winch, and internal Wasmtime packages. The Windows node graph still used `sc-executor-wasmtime 0.48.0`. Cargo Audit found 29 blockchain matches with the same RustSec snapshot, down from 38. All nine Wasmtime advisories in the baseline inventory cleared. The 13 unmaintained and 13 unsound warnings remained. The tables below preserve the baseline findings at `1546e3a`.

The Windows MSVC locked release build completed in 27 minutes 50 seconds. The runtime builder warned about adjusting a Wasm blob's modification time, and MSVC reported missing OpenSSL debug symbols (LNK4099). The resulting executable exported a raw genesis and served runtime version 102. Three signed counter transactions finalized on a fresh local chain, with counters Alice 2 and Bob 1. Estimated and charged fees matched for all three transactions. The patched-only loopback rehearsal finalized height 2, held at 4 during partition, recovered to 6, and advanced to 7 after a validator restart. Safe RPC rejected the peer-administration call.

The previous and patched binaries' built-in `local` genesis differed only at the `:code` storage key. The embedded compressed Wasm changed from SHA-256 `54bca693a39a82caa690f0c5f91cf1f290488f2677812ce8a2155542664b49a3` to `6903829473fc9e7df90acf99cca139200d50019c6e7e630ff42edc6a6d9774d3`. An old node and a patched node both started from the same previously exported raw genesis and reported genesis block `0xdcb8a6d0fccd908fc395909e7ac3ae6f28b4d0b5cd7a8077021392583c0cf0d6`. They agreed at finalized height 2, held at 4 during a loopback partition, recovered at 6, and advanced to 7 after the patched node restarted. Use the established raw chain spec when upgrading an existing testnet.

The audited blockchain lockfile SHA-256 is `985e83fc610a861a09e1a6e2f427caf8167f4b0180f097fdd64f1f92b0bcc1b6`. The tested executable SHA-256 is `1ee1e8b3e3a8f6a308a4d1c77b886b2756935c0aa42a8df04eb0d96289205674`.

```powershell
cargo +1.100.1-x86_64-pc-windows-msvc update --manifest-path blockchain/Cargo.toml -p wasmtime@36.0.23 --precise 36.0.24
cargo +1.100.1-x86_64-pc-windows-msvc tree --locked --manifest-path blockchain/Cargo.toml --target x86_64-pc-windows-msvc -p solochain-template-node -e normal -i wasmtime@36.0.24 --depth 2
cargo +1.100.1-x86_64-pc-windows-msvc build --manifest-path blockchain/Cargo.toml --locked --release -p solochain-template-node -j 2
python blockchain/tests/phase8-local.py --node blockchain/target/release/solochain-template-node.exe
```

Use the [MSVC environment](WINDOWS_SETUP.md#phase-1-tool-locations) for the build. To compare genesis, export the `local` chain as raw JSON with `export-chain-spec --chain local --raw` using both executables and compare `genesis.raw`. For the mixed-version check, run Alice on the previous executable and Bob on the patched executable, both using the same saved raw genesis and fresh validator stores.

### Blockchain JSON and Noise patch retest

On 2026-12-08, the blockchain lockfile updated `serde_json` from `1.0.154` to `1.0.157` and `snow` from `0.9.6` to `0.9.7`. The final lockfile retained the prior transitive package selections and changed only those two packages' versions and checksums relative to the Wasmtime-only lockfile. Cargo metadata and dependency trees resolved with `--locked --offline`. The node graph uses `snow 0.9.7` through both `libp2p-noise` and `litep2p`. The Windows node and the no-default-features Wasm runtime graphs use `serde_json 1.0.157`.

Cargo Audit with RustSec snapshot `b5747e8` dropped from 29 to 26 blockchain matches. The three cleared advisories are [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html), [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html), and [RUSTSEC-2026-0626](https://rustsec.org/advisories/RUSTSEC-2026-0626.html). The lockfile SHA-256 is `439ad9de3431537655ef35b6ca1d8a490c1ef4cbcb61c434c77b889e5dacf19d`.

The locked offline release build completed in 18 minutes 52 seconds using Rust MSVC 1.100.1 and two jobs. The runtime builder and linker repeated the blob modification-time and OpenSSL debug-symbol warnings from the Wasmtime build. The executable SHA-256 is `1b1c4fb43e9f8ba0cc3dea114a8ea37b3e6aaa07a3c5b6e0496758a10fff1abb`. Safe loopback RPC returned runtime spec version 102. Three signed counter transactions finalized, reached Alice 2 and Bob 1, and paid the estimated fees. Two patched validators finalized block 2, held at 4 during partition, recovered to 6, and finalized 7 after a restart.

The packaged `local` genesis differed from the Wasmtime-only binary at `:code`. The new compressed Wasm SHA-256 is `d008c4fccacd45a3ca4fbf6d366b8905124cc7f09394976a2998c4de34e63614`. The mixed-version test used a Wasmtime-only validator with `litep2p` and a validator with the new JSON and Noise patches using `libp2p`. Both started from the original saved raw genesis and reported the same genesis block hash. They finalized block 2, held at 4 during the partition, recovered to 7, and finalized 8 after the patched validator restarted. The test used fresh stores on Windows loopback.

Run the same [MSVC environment](WINDOWS_SETUP.md#phase-1-tool-locations) and release build shown above with `--offline` after caching the locked crates. Reuse the saved original raw chain spec for the mixed-version rehearsal. Set the old validator's `--network-backend litep2p` and the patched validator's `--network-backend libp2p`.

### Remaining blockchain exposure review

On 2026-12-08, the post-patch lockfile still matched 26 RustSec vulnerability entries. The normal node dependency graphs each contained the same 18 matches on Windows x64 MSVC, Linux x64 GNU, and macOS arm64. The no-default-features Wasm runtime graph contained two of those entries, `crypto-bigint 0.5.5` and `curve25519-dalek 4.1.3`. Eight lockfile matches were absent from all four tested normal graphs: `h2 0.3.27`, `libp2p-quic 0.11.1`, `ring 0.16.20`, four entries for `rustls-webpki 0.101.7`, and `ruzstd 0.8.3`. These results describe Cargo resolution. Build, development, and alternate-feature configurations need separate assessment where they are shipped or used.

| Group | Matches in the native node graphs | Evidence and next decision |
| --- | ---: | --- |
| Hickory DNS and mDNS | 13 | The Windows inverse graph shows `libp2p-dns` and `libp2p-mdns` using Hickory 0.24.4, with no DNSSEC features on that branch. Eight DNSSEC entries require validation to be enabled. The text-parser entries still need a call-path review. Keep DNS message handling open, particularly in libp2p DNS transports and when mDNS is enabled. The separate litep2p resolver already uses Hickory 0.26.4. Cargo rejected moving the old branch to 0.26.4 because its parents require `^0.24.1`. The registry's `sc-network 0.62.0` still requires libp2p `^0.54.1`. A newer libp2p release has Hickory 0.26 through its DNS and mDNS packages. Evaluate an SDK-supported transport update or targeted upstream backport. [DNS decoding advisory](https://rustsec.org/advisories/RUSTSEC-2026-0491.html) · [DNSSEC advisory](https://rustsec.org/advisories/RUSTSEC-2026-0514.html) |
| Legacy zstd streaming | 1 | The Windows graph enables only `std` on `zstd-safe 6.0.6`. The inspected SDK runtime blob path uses a bounded read-side decoder, which the advisory excludes. Keep the inventory entry open for other features and the exact release binary. Cargo rejected `zstd-safe 7.4.2` because `zstd 0.12.4` requires `^6.0.3`. Both SDK parents still require zstd `^0.12.4`, so moving to zstd 0.13 requires an upstream or coordinated parent change. [zstd advisory](https://rustsec.org/advisories/RUSTSEC-2026-0403.html) |
| Certificate roots | 1 | `libp2p-websocket 0.44.0` uses the old root bundle. The libp2p transport constructs a WSS path and the dependency is also enabled by telemetry. Review WSS and telemetry in the release configuration. Cargo rejected the new root bundle because the websocket crate requires `^0.25`. Review this alongside the transport update. [Trust-store advisory](https://rustsec.org/advisories/RUSTSEC-2026-0381.html) |
| Cryptography | 3 | The old elliptic-curve dependency constrains `crypto-bigint` to the 0.5 line. Trace the secret-bearing operations before selecting a coordinated update. RustSec excludes the X25519-only operation provided by the native graph's sole `curve25519-dalek 5.0.0` consumer. Cargo can resolve 5.1.0 in a dry run, so this remains a candidate for a later validated build. The 4.1.3 advisory depends on the affected nightly AVX-512 backend. [Timing advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html) · [Curve25519 advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) |

The private LAN validator rehearsal uses numeric peer addresses with mDNS and telemetry disabled. This limits which transport paths are exercised while the upstream compatibility work is pending. The review made no changes to the lockfile, binary, or testnet. It used graphs, manifests, and source inspection without reproducing vulnerable behavior.

```powershell
$tc = '+1.100.1-x86_64-pc-windows-msvc'
$manifest = 'blockchain/Cargo.toml'
foreach ($target in 'x86_64-pc-windows-msvc','x86_64-unknown-linux-gnu','aarch64-apple-darwin') {
    cargo $tc tree --manifest-path $manifest --locked --offline -p solochain-template-node --target $target -e normal --prefix none
}
cargo $tc tree --manifest-path $manifest --locked --offline -p solochain-template-node --target x86_64-pc-windows-msvc -e normal,features -i hickory-proto@0.24.4 --depth 6
cargo $tc tree --manifest-path $manifest --locked --offline -p solochain-template-node --target x86_64-pc-windows-msvc -e normal,features -i zstd-safe@6.0.6 --depth 6
cargo $tc update --manifest-path $manifest --offline --dry-run -p hickory-proto@0.24.4 --precise 0.26.4
cargo $tc update --manifest-path $manifest --offline --dry-run -p zstd-safe@6.0.6 --precise 7.4.2
```

### Transport update and backport evaluation

On 2026-12-08, crates.io listed `sc-network 0.62.0` as the latest non-yanked release. The upstream SDK manifest at `d934f3331617236d4cbca2b5b69c52fa689c8734` still selected libp2p `0.54.1`, and the upstream upgrade issue remained open. The manifest already selected a newer litep2p release. The old libp2p requirement therefore persists even at that upstream revision. Adopting a newer libp2p in this workspace would require coordinated SDK changes, including the transport and telemetry dependency paths. [SDK manifest](https://github.com/paritytech/polkadot-sdk/blob/d934f3331617236d4cbca2b5b69c52fa689c8734/Cargo.toml) · [SDK issue 13939](https://github.com/paritytech/polkadot-sdk/issues/13939)

The upstream Hickory change for RUSTSEC-2026-0491 is limited to its DNS message decoder. A targeted backport would address that advisory only and would introduce a locally maintained dependency for the legacy transport. Defer the fork while the private rehearsal can use the existing litep2p 0.17.0 transport, whose resolver uses Hickory 0.26.4. For this profile, use numeric IP/TCP peer addresses, disable mDNS and telemetry, and retain the established raw chain spec. The legacy branch remains in the binary dependency graph. The profile provides local compatibility evidence and leaves the release advisory open. [Hickory advisory](https://rustsec.org/advisories/RUSTSEC-2026-0491.html) · [Windows loopback procedure](TESTNET.md#reproduce-on-windows)

The remediation criterion for the legacy branch is a reviewed SDK transport upgrade, or a separately reviewed backport if a deployment requires the old libp2p DNS path before the SDK update. An SDK change needs a locked audit, mixed-backend interoperability checks, existing-genesis finality, and a comparison of packaged Wasm and raw genesis.

The final Windows loopback run used two litep2p validators on the previously saved raw genesis, `0xdcb8a6d0fccd908fc395909e7ac3ae6f28b4d0b5cd7a8077021392583c0cf0d6`. They agreed at finalized height 2, stayed at 4 during the network partition, recovered to 7 in 4.69 seconds, and reached 8 after Bob restarted with his original peer identity. Safe RPC rejected the peer administration call. The harness rejected a spec with a bootnode, a spec without raw storage, and a non-object JSON file before starting validators. The lockfile and release binary retained the hashes in the JSON and Noise retest.

### Cryptographic dependency review

On 2026-12-08, the Windows and Wasm graphs resolved `crypto-bigint 0.5.5` through `elliptic-curve 0.13.8`. The SDK's `k256 0.13.4` path supplies ECDSA signing with private key material when `full_crypto` is enabled. Transaction execution through the runtime's ECDSA `MultiSignature` arm checks and recovers from the public signature and message data. The native node also has a `p256 0.13.2` path in `sc-network`. That code derives and uses a certificate signing key from the node secret when a WebRTC Direct listener is configured. The private TCP-only validator procedure does not configure such a listener. These call paths distinguish signing and certificate generation from verification. They do not establish timing behavior for the compiled artifacts. [RustSec timing advisory](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)

Cargo rejected the available non-yanked `crypto-bigint 0.7.12` in a dry run because the locked elliptic-curve crate requires `^0.5`. The published `p256 0.14.0` and `k256 0.14.0` use elliptic-curve 0.14, which accepts the patched crypto-bigint line. Evaluate those upgrades together with the consuming SDK packages. Retain the private TCP-only profile while assessing the WebRTC path. The advisory recommends a non-yanked release from `0.7.9` onward.

The Windows graph uses `curve25519-dalek 5.0.0` through `x25519-dalek 3.0.0`, whose X25519 operation is excluded by the advisory. The Wasm graph has only the 4.1.3 line and targets `wasm32`, outside the advisory's x86-64 AVX-512 conditions. The Windows baseline uses stable Rust, which excludes the documented 4.1.3 nightly backend condition. Cargo rejected a direct upgrade from 4.1.3 to 5.1.0 because the locked `ed25519-zebra 4.2.0` requires `>=4.0, <4.2`. The published zebra 5.0.1 uses the 5.1 line. Review the SDK and the other Ed25519 parents together and record compiler and backend flags for the exact release. [Curve25519 advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)

Reproduced the dependency decisions with `cargo tree --locked --offline -e normal,features -i <crate@version>` for the Windows node and the no-default-features Wasm runtime, and `cargo update --offline --dry-run -p <crate@version> --precise <candidate>` from the blockchain workspace using Rust MSVC 1.100.1. The review made no dependency changes.

The existing Windows release binary ran a fresh loopback `--dev` chain at runtime spec version 102. A temporary variant of `blockchain/tests/phase2-counter.mjs` funded a disposable ECDSA account from the sr25519 development Alice account with one UNIT, waited for the transfer to finalize, and used that ECDSA account for Bob's counter call. Three counter increments finalized. The counters were Alice 2 and the ECDSA account 1. The ECDSA call's charged fee was 740,885,109 base units against an estimate of 740,885,108. This exercises signature compatibility and runtime verification. It provides no timing measurements or native signing side-channel evidence.

### Existing binary scan

Cargo Audit 0.22.2 scanned the Windows blockchain and resource executables against the same pinned RustSec snapshot. It recovered 324 dependency entries and 16 matches from the blockchain executable, and 117 entries and one match from the resource executable. The blockchain entries covered the two Curve25519 versions, the legacy Hickory branch and zstd-safe. The resource entry was Curve25519 4.1.3. Both commands returned exit code 1 with findings. The executables lack embedded Cargo Auditable inventories, so the scanner recovered only some dependencies from panic strings. An omitted match, including the blockchain `crypto-bigint` match, remains in the lockfile assessment. [Cargo Audit binary scan documentation](https://github.com/rustsec/rustsec/blob/main/cargo-audit/README.md#cargo-audit-bin-subcommand)

```powershell
& $auditExe audit --db $rustsecDb --no-fetch --no-yanked --format json bin blockchain/target/release/solochain-template-node.exe
& $auditExe audit --db $rustsecDb --no-fetch --no-yanked --format json bin crates/resource-node/target/debug/resource-node.exe
```

### Audit commands

Use the [official Cargo Audit release](https://github.com/RustSec/rustsec/releases/tag/cargo-audit/v0.22.2). The Windows archive used in this run matched the published SHA-256 `0a7316540862c13d954f648917ceacca593747baed6eec180fafa590be2710ab`. Clone the advisory database and check out the exact revision above. From PowerShell, set paths to the auditor and database and run these commands against the project source.

```powershell
$lockfiles = 'blockchain/Cargo.lock','crates/resource-node/Cargo.lock','apps/node-desktop/src-tauri/Cargo.lock'
foreach ($lockfile in $lockfiles) {
    & $auditExe audit --db $rustsecDb --no-fetch --json --file $lockfile
}
```

Use the matching `Cargo.toml` for each lockfile to resolve the Windows dependency graphs without building. Inspect the no-default-features Wasm runtime separately.

```powershell
cargo +1.100.1-x86_64-pc-windows-msvc tree --locked --offline --manifest-path $manifest --target x86_64-pc-windows-msvc -e normal,build,dev --prefix none
cargo +1.100.1-x86_64-pc-windows-msvc tree --locked --offline --manifest-path blockchain/Cargo.toml -p solochain-template-runtime --target wasm32v1-none --no-default-features -e normal --prefix none
```

## Vulnerability inventory

| Crate | RustSec advisory | Lockfiles | Windows graph | Patched requirements in RustSec |
| --- | --- | --- | --- | --- |
| `crypto-bigint 0.5.5` | [RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html) | Blockchain | Blockchain | `>=0.7.6` |
| `curve25519-dalek 4.1.3` | [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) | Blockchain, Resource node, Desktop | Blockchain, Resource node, Desktop | `>=5.1.0` |
| `curve25519-dalek 5.0.0` | [RUSTSEC-2026-0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) | Blockchain | Blockchain | `>=5.1.0` |
| `h2 0.3.27` | [RUSTSEC-2026-0258](https://rustsec.org/advisories/RUSTSEC-2026-0258.html) | Blockchain, Resource node, Desktop | — | `>=0.4.16` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0119](https://rustsec.org/advisories/RUSTSEC-2026-0119.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.1` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0487](https://rustsec.org/advisories/RUSTSEC-2026-0487.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.2` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0489](https://rustsec.org/advisories/RUSTSEC-2026-0489.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.2` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0490](https://rustsec.org/advisories/RUSTSEC-2026-0490.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.2` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0491](https://rustsec.org/advisories/RUSTSEC-2026-0491.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.2` |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0505](https://rustsec.org/advisories/RUSTSEC-2026-0505.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0511](https://rustsec.org/advisories/RUSTSEC-2026-0511.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0512](https://rustsec.org/advisories/RUSTSEC-2026-0512.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0530](https://rustsec.org/advisories/RUSTSEC-2026-0530.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0531](https://rustsec.org/advisories/RUSTSEC-2026-0531.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0550](https://rustsec.org/advisories/RUSTSEC-2026-0550.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-proto 0.24.4` | [RUSTSEC-2026-0551](https://rustsec.org/advisories/RUSTSEC-2026-0551.html) | Blockchain, Resource node, Desktop | Blockchain | None listed |
| `hickory-resolver 0.24.4` | [RUSTSEC-2026-0514](https://rustsec.org/advisories/RUSTSEC-2026-0514.html) | Blockchain, Resource node, Desktop | Blockchain | `>=0.26.2` |
| `libp2p-quic 0.11.1` | [RUSTSEC-2026-0525](https://rustsec.org/advisories/RUSTSEC-2026-0525.html) | Blockchain, Resource node, Desktop | — | `>=0.13.1` |
| `ring 0.16.20` | [RUSTSEC-2025-0009](https://rustsec.org/advisories/RUSTSEC-2025-0009.html) | Blockchain, Resource node, Desktop | — | `>=0.17.12` |
| `rustls-webpki 0.101.7` | [RUSTSEC-2026-0098](https://rustsec.org/advisories/RUSTSEC-2026-0098.html) | Blockchain, Resource node, Desktop | — | `>=0.103.12, <0.104.0-alpha.1` or `>=0.104.0-alpha.6` |
| `rustls-webpki 0.101.7` | [RUSTSEC-2026-0099](https://rustsec.org/advisories/RUSTSEC-2026-0099.html) | Blockchain, Resource node, Desktop | — | `>=0.103.12, <0.104.0-alpha.1` or `>=0.104.0-alpha.6` |
| `rustls-webpki 0.101.7` | [RUSTSEC-2026-0104](https://rustsec.org/advisories/RUSTSEC-2026-0104.html) | Blockchain, Resource node, Desktop | — | `>=0.103.13, <0.104.0-alpha.1` or `>=0.104.0-alpha.7` |
| `rustls-webpki 0.101.7` | [RUSTSEC-2026-0382](https://rustsec.org/advisories/RUSTSEC-2026-0382.html) | Blockchain, Resource node, Desktop | — | `>=0.103.16, <0.104.0-alpha.1` or `>=0.104.0-alpha.8` |
| `ruzstd 0.8.3` | [RUSTSEC-2026-0344](https://rustsec.org/advisories/RUSTSEC-2026-0344.html) | Blockchain | — | `>=0.9.1` |
| `serde_json 1.0.154` | [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html) | Blockchain | Blockchain | `>=1.0.157` |
| `serde_json 1.0.154` | [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html) | Blockchain | Blockchain | `>=1.0.157` |
| `snow 0.9.6` | [RUSTSEC-2026-0626](https://rustsec.org/advisories/RUSTSEC-2026-0626.html) | Blockchain | Blockchain | `>=0.10.2` or `^0.9.7` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0633](https://rustsec.org/advisories/RUSTSEC-2026-0633.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0634](https://rustsec.org/advisories/RUSTSEC-2026-0634.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0637](https://rustsec.org/advisories/RUSTSEC-2026-0637.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0638](https://rustsec.org/advisories/RUSTSEC-2026-0638.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0639](https://rustsec.org/advisories/RUSTSEC-2026-0639.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0640](https://rustsec.org/advisories/RUSTSEC-2026-0640.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0642](https://rustsec.org/advisories/RUSTSEC-2026-0642.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0646](https://rustsec.org/advisories/RUSTSEC-2026-0646.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `wasmtime 36.0.23` | [RUSTSEC-2026-0648](https://rustsec.org/advisories/RUSTSEC-2026-0648.html) | Blockchain | Blockchain | `>=36.0.24, <37.0.0` or `>=48.0.11, <49.0.0` or `>=50.0.4, <51.0.0` or `>=51.0.1` |
| `webpki-roots 0.25.4` | [RUSTSEC-2026-0381](https://rustsec.org/advisories/RUSTSEC-2026-0381.html) | Blockchain | Blockchain | `>=1.0.10` |
| `zstd-safe 6.0.6` | [RUSTSEC-2026-0403](https://rustsec.org/advisories/RUSTSEC-2026-0403.html) | Blockchain | Blockchain | `^7.4.0` or `>=8.2.0` |

## Informational warnings

| Kind | Crate | RustSec advisory | Lockfiles |
| --- | --- | --- | --- |
| unmaintained | `chrono 0.4.45` | [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) | Blockchain, Desktop |
| unmaintained | `derivative 2.2.0` | [RUSTSEC-2024-0388](https://rustsec.org/advisories/RUSTSEC-2024-0388.html) | Blockchain |
| unmaintained | `fxhash 0.2.1` | [RUSTSEC-2025-0057](https://rustsec.org/advisories/RUSTSEC-2025-0057.html) | Blockchain |
| unmaintained | `instant 0.1.13` | [RUSTSEC-2024-0384](https://rustsec.org/advisories/RUSTSEC-2024-0384.html) | Blockchain |
| unmaintained | `libsecp256k1 0.7.2` | [RUSTSEC-2025-0161](https://rustsec.org/advisories/RUSTSEC-2025-0161.html) | Blockchain |
| unmaintained | `parity-wasm 0.45.0` | [RUSTSEC-2022-0061](https://rustsec.org/advisories/RUSTSEC-2022-0061.html) | Blockchain |
| unmaintained | `paste 1.0.15` | [RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436.html) | Blockchain, Resource node, Desktop |
| unmaintained | `pin-utils 0.1.1` | [RUSTSEC-2026-0441](https://rustsec.org/advisories/RUSTSEC-2026-0441.html) | Blockchain |
| unmaintained | `proc-macro-error 1.0.4` | [RUSTSEC-2024-0370](https://rustsec.org/advisories/RUSTSEC-2024-0370.html) | Blockchain |
| unmaintained | `proc-macro-error2 2.0.1` | [RUSTSEC-2026-0173](https://rustsec.org/advisories/RUSTSEC-2026-0173.html) | Blockchain |
| unmaintained | `ring 0.16.20` | [RUSTSEC-2025-0010](https://rustsec.org/advisories/RUSTSEC-2025-0010.html) | Blockchain, Resource node, Desktop |
| unmaintained | `smallstr 0.3.1` | [RUSTSEC-2026-0215](https://rustsec.org/advisories/RUSTSEC-2026-0215.html) | Blockchain |
| unmaintained | `unsafe-libyaml 0.2.11` | [RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449.html) | Blockchain |
| unsound | `lru 0.12.5` | [RUSTSEC-2026-0002](https://rustsec.org/advisories/RUSTSEC-2026-0002.html) | Blockchain, Resource node, Desktop |
| unsound | `lru 0.12.5` | [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) | Blockchain, Resource node, Desktop |
| unsound | `lru 0.16.4` | [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) | Blockchain |
| unsound | `lru 0.7.8` | [RUSTSEC-2026-0253](https://rustsec.org/advisories/RUSTSEC-2026-0253.html) | Blockchain |
| unsound | `memmap2 0.5.10` | [RUSTSEC-2026-0186](https://rustsec.org/advisories/RUSTSEC-2026-0186.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0395](https://rustsec.org/advisories/RUSTSEC-2026-0395.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0397](https://rustsec.org/advisories/RUSTSEC-2026-0397.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0399](https://rustsec.org/advisories/RUSTSEC-2026-0399.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0400](https://rustsec.org/advisories/RUSTSEC-2026-0400.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0401](https://rustsec.org/advisories/RUSTSEC-2026-0401.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0402](https://rustsec.org/advisories/RUSTSEC-2026-0402.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0404](https://rustsec.org/advisories/RUSTSEC-2026-0404.html) | Blockchain |
| unsound | `zstd-safe 6.0.6` | [RUSTSEC-2026-0406](https://rustsec.org/advisories/RUSTSEC-2026-0406.html) | Blockchain |
