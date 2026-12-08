# Phase 8 testnet exercises

The local harness runs validators as separate processes with independent state directories and P2P keys. Two switchable TCP forwarders connect their public P2P addresses. It cuts those links with both validators running and checks the live peer count, best height, and finalized height. It restores the links, compares the finalized hash at a common height, then restarts one validator with its original database and key. The resource exercise runs a source and a replica, verifies fresh downloads, stops the source, stops the last replica, and restarts the replica.

## Reproduce on Windows

Run from the repository root with Python 3.10 or later and the existing [Solochain release](BUILD_AND_RUN.md) and [resource node development](RESOURCE_NETWORK.md) binaries. Either executable can be supplied independently to run its exercise alone.

```powershell
python -B -u blockchain/tests/phase8-local.py `
  --node (Resolve-Path blockchain/target/release/solochain-template-node.exe).Path `
  --resource-node (Resolve-Path crates/resource-node/target/debug/resource-node.exe).Path
```

The harness uses loopback addresses, safe RPC, disposable keys, and separate temporary data directories. It writes a `report.json` next to the process logs and stops the processes it starts. The report records CPU seconds used between two samples, working-set bytes and private bytes at the second sample, and file lengths. Validator measurements come from a connected idle period after finality starts. Resource measurements cover three sequential fresh readers of the same 1 MiB object on loopback. Reported latency includes process startup, discovery, transfer, verification, and local disk writes. File lengths are apparent sizes. These measurements provide a development baseline for the tested host and workload.

To rehearse the litep2p profile against a saved genesis on one PC, supply a raw `local` chain spec with the development Alice and Bob authorities and an empty bootnode list. The harness compares both genesis block hashes and runs the partition and restart sequence with mDNS and telemetry disabled.

```powershell
python -B -u blockchain/tests/phase8-local.py --node blockchain/target/release/solochain-template-node.exe --chain-spec ./saved-local.raw.json --network-backend litep2p
```

Supply an export made with `export-chain-spec --chain local --raw` from the binary that established that local genesis. The harness creates fresh validator stores. See the [transport decision](RUST_DEPENDENCY_AUDIT.md#transport-update-and-backport-evaluation) for the limits of this profile.

### Settlement and negative cases

Start a fresh single-validator `dev` chain using [the local command](BUILD_AND_RUN.md) and stop it after the test. The script requires the development chain name and restricts its RPC to numeric loopback. It deliberately submits malformed test inputs using public development accounts. Use no real funds or credentials.

```powershell
$client = Join-Path $env:TEMP ('anonchamed-economy-' + [guid]::NewGuid().ToString('N'))
New-Item -Path $client -ItemType Directory | Out-Null
npm.cmd install --prefix $client --ignore-scripts --no-audit --no-fund @polkadot/api@17.0.2
$env:ANONCHAMED_RESOURCE_NODE = (Resolve-Path crates/resource-node/target/debug/resource-node.exe).Path
Copy-Item blockchain/tests/phase4-economy.mjs $client
node (Join-Path $client 'phase4-economy.mjs') --check-rejected-calls
```

The test covers wallet-bound registration, unauthorized verifier origin, challenge mismatch, the successful retrieval and payout path, voucher value substitution, and voucher replay. It checks that a rejected attestation leaves the contract unchanged and that a rejected voucher leaves its paid amount at zero. Transaction fees are charged independently of settlement. The existing pallet and resource tests cover expiry, escrow rollback, supply conservation, wrong-node rejection, cached-proof rejection, and bounded frames. The development verifier remains trusted to perform its retrieval honestly. One successful point-in-time retrieval provides no evidence of continuous retention or independent replicas.

### Anonymous route

Run the [private Tor harness](PRIVACY.md) on the same host. It verifies a rendezvous circuit through distinct relay identities, a signed post and object round trip, and an HTTP error after stopping Tor while the direct backend remains available. The test does not model independent relay operators, observer coverage, network delay, or relay compromise. Timing and traffic size remain visible to observers who can compare both ends. [Tor threat model](https://support.torproject.org/about-tor/security/attacks-on-onion-routing/)

## Distributed acceptance

The local `local` and `dev` presets use public development authority and sudo keys and are confined to loopback exercises. A multi-host rehearsal needs an agreed isolated network, named validator and resource operators, and a shared custom genesis file. Each validator operator supplies its own Aura and GRANDPA public keys. The genesis file sets those authorities, test-only balances, and the explicitly designated development verifier. Distribute the same genesis file and verify its hash before starting nodes. Keep authority secrets in each operator's local keystore, use separate P2P identities, and retain loopback-only safe RPC. Exchange only the reachable test-network P2P addresses and public peer identities.

### Prepare the shared genesis

The manifest contains four fields. All account and authority keys in the manifest are 32-byte public keys in `0x` hex form.

| Field | Value |
| --- | --- |
| `id` | A distinct lowercase rehearsal identifier starting with `testnet-`. |
| `validators` | An object keyed by 4–16 operator labels. Each value contains `aura` and `grandpa` public keys. Aura uses sr25519 and GRANDPA uses ed25519. |
| `sudo` | The public account ID of the test coordinator. In this runtime the development storage verifier requires Root. |
| `balances` | An object mapping public test wallet IDs to whole UNIT amounts. Include the sudo wallet. The generator requires separate wallet and validator keys and rejects common built-in development keys. |

```powershell
$node = (Resolve-Path blockchain/target/release/solochain-template-node.exe).Path
python -B blockchain/tests/phase8-spec.py build --node $node --manifest ./operators.json --out ./testnet.raw.json
Get-FileHash ./testnet.raw.json -Algorithm SHA256
```

The generator uses the built binary's runtime Wasm, sets equal GRANDPA weights, replaces the built-in authorities and balances, and has the same binary export the raw genesis. It writes no private keys and refuses to overwrite existing outputs. Distribute the raw file and verify its SHA-256 against the coordinator's value. A change to the authorities, funding, or Wasm requires a fresh testnet data directory and a new agreed artifact.

### Start each validator

Use a dedicated base directory on each host. Import the operator's Aura and GRANDPA secrets interactively into its local keystore. Generate a separate network key once, record its peer ID, and retain the same file through restarts.

```powershell
$spec = (Resolve-Path ./testnet.raw.json).Path
$base = Join-Path (Get-Location) 'testnet-node'
$networkKey = Join-Path (Get-Location) 'testnet-network.key'
& $node key insert --chain $spec --base-path $base --key-type aura --scheme sr25519
& $node key insert --chain $spec --base-path $base --key-type gran --scheme ed25519
& $node key generate-node-key --file $networkKey
```

Set `$listenAddress` to the validator's IP/TCP multiaddress on the isolated network. Set `$bootnode` to a reachable operator's complete multiaddress with a `/p2p/<peer-id>` suffix. The first validator can omit `--bootnodes` and supply its reachable address to other operators. Each host exposes P2P only on the agreed network and keeps RPC on loopback.

```powershell
& $node --chain $spec --base-path $base --validator --node-key-file $networkKey `
  --listen-addr $listenAddress --bootnodes $bootnode --rpc-port 9944 `
  --rpc-methods safe --no-mdns --no-prometheus --no-telemetry
```

### Record agreement and availability

At an agreed block height greater than zero, every operator takes a local snapshot. The command checks that the requested block is already finalized before it exports the report. The coordinator compares reports at that same height.

```powershell
python -B blockchain/tests/phase8-spec.py snapshot --rpc-port 9944 --operator validator-a --height 20 --out ./validator-a.json
python -B blockchain/tests/phase8-spec.py compare ./validator-a.json ./validator-b.json ./validator-c.json ./validator-d.json
```

Compare checks the genesis hash, common height, and finalized block hash. It rejects repeated peer IDs and operator labels. These unsigned reports support operator-to-operator verification and should be exchanged over an agreed channel. Separate report identities alone do not prove separate machines or operators.

#### Two-PC validator finality rehearsal

With two physical test PCs available, place two of the four disposable authorities on each PC. Prepare the Aura, GRANDPA, and P2P keys under each operator's local account. Exchange only public authority keys and peer IDs before building the shared raw genesis. Verify the genesis hash on both PCs once the validators can communicate. Collect reports for the same finalized height while all four validators are online.

Powering down one PC removes two authorities at once. While the other two remain running, observe the lack of new finalized blocks. After the powered-down PC returns, start its two validators using the same data directories and keys. Check that finality resumes and the reports agree on a block finalized after recovery. This layout exercises quorum loss and recovery. To verify that finality continues through one physical host outage, put one authority on each of four independent PCs.

#### Probe resource failover from a separate reader

Use an agreed test file of at most 1 MiB. Import it on the source and configure the replica to pull its digest. Place them on separate hosts. Use a third host as the reader. Record each resource node's peer multiaddress and its public Ed25519 resource key. The desktop app shows the key under **Resource identity**. Set `$sourcePeer`, `$sourceKey`, `$replicaPeer`, `$replicaKey`, `$digest`, and `$bytes` from those observations.

```powershell
$resource = (Resolve-Path crates/resource-node/target/debug/resource-node.exe).Path
$probe = 'crates/resource-node/tests/phase8-probe.py'
python -B $probe --node $resource --peer $sourcePeer --node-key $sourceKey --digest $digest --bytes $bytes --stage baseline --samples 15 --out baseline.json
# After the source operator stops the source:
python -B $probe --node $resource --peer $replicaPeer --node-key $replicaKey --digest $digest --bytes $bytes --stage source-down --out source-down.json
# After both operators confirm their nodes have stopped:
python -B $probe --node $resource --peer $replicaPeer --node-key $replicaKey --digest $digest --bytes $bytes --stage all-down --out all-down.json
# After the replica restarts on its previous address with its existing store:
python -B $probe --node $resource --peer $replicaPeer --node-key $replicaKey --digest $digest --bytes $bytes --stage replica-back --out replica-back.json
```

Each attempt starts an empty reader store, contacts the named peer directly, and checks the peer identity, digest, and byte length. The outage stage requires a timeout and an empty result. An invalid peer key or another error fails the check. The report records end-to-end retrieval latency, including reader process startup, and preserves the selected peer and stage. The outage report measures the named peer and relies on operators to confirm which providers have stopped. Keep the replica's data directory and explicit listen address through the restart.

On independent hosts, repeat the checks for initial sync, loss of peer links with validators still running, catch-up after restoring links, and bounded contention during churn. Compare finalized hashes across operators. Place the source and the last replica on separate hosts, then repeat the availability checks. Schedule peak and sustained resource measurements with documented CPU, RAM, disk, and network conditions. Include protocol and economic review by participants outside the implementation team before any mainnet-readiness work.

### Windows and WSL2 rehearsal

An existing WSL2 distribution offers a Linux guest for the resource failover test. Under NAT, run `hostname -I` and `ip -4 route show default` inside WSL. Bind the Windows source to the Windows-side guest gateway address. If Windows can reach the guest's private interface directly, bind the replica to that address. If the direct path is unavailable and WSL localhost forwarding is active, bind the replica to `127.0.0.1` inside WSL and use the forwarded port from Windows. The VM addresses may change when WSL restarts. This rehearsal leaves the existing firewall and WSL networking mode in place. [WSL networking](https://learn.microsoft.com/en-us/windows/wsl/networking)

Use the Windows MSVC resource node for the source and a native Linux build of the same resource-node lockfile for the replica. Build the guest binary with `cargo build --locked --manifest-path crates/resource-node/Cargo.toml` using Rust 1.100.1 and a Linux-compatible linker. Give the source and replica different stores, preserve the replica's store through its restart, and pass the source's complete P2P address to the replica as `--bootstrap`. The replica's `--replicate` argument takes the fixture's SHA-256 digest. After the replica obtains the object, run the four probe stages from Windows against the replica's reachable address. Use the same replica TCP port after restarting it.

The Windows source and reader share one host. The WSL2 replica runs in the Linux guest and reaches the source through the private VM interface. This checks the host–guest boundary and replication between native Windows and Linux executables. Independent machines are needed to test loss of the physical host.

#### Load and restart the WSL2 replica

The load harness starts a dedicated WSL2 resource node with a synthetic 1 MiB object already stored. It uses the existing WSL localhost forwarding to reach that replica. It first verifies a warm-up read, then runs repeated fresh Windows readers at each concurrency level. It stops the replica once it sees established connections and outstanding readers, observes their outcomes, and restarts on the same port and store. The test requires the peer identity to match and verifies a fresh batch after restart.

```powershell
$linuxNode = '/absolute/path/to/Linux/resource-node'
python -B -u crates/resource-node/tests/phase8-wsl-load.py `
  --distro Ubuntu-24.04 --replica $linuxNode `
  --reader crates/resource-node/target/debug/resource-node.exe `
  --concurrency 4 8 --seconds 22
```

The evidence directory contains `report.json` and both replica logs. The report shows verified payload MiB per second, median and p95 retrieval time, timeouts, Linux process CPU seconds, and peak resident memory. Retrieval times include Windows reader startup. Linux loopback byte counters include transport overhead and traffic from other loopback activity. Peak resident memory is the replica process's high-water mark since it started. Recovery time covers starting the replica and verifying the full batch after restart. Keep other concurrent VM workloads out of the test when comparing runs.
