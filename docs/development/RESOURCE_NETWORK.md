# Resource network development

The [resource node](../../crates/resource-node/Cargo.toml) is a standalone Rust crate with its own lockfile. Its peers use Kademlia to locate providers by SHA-256 content ID. Identify supplies peer listen addresses. TCP carries Noise-authenticated connections with Yamux streams. A reachable bootstrap peer introduces a new node to the resource network. Bootstrap nodes can be operated by any participant. [libp2p 0.54.1](https://docs.rs/libp2p/0.54.1/libp2p/)

The content protocol requests a 32-byte SHA-256 digest. A response is either a one-byte missing-object status or a found-object status followed by a four-byte big-endian length and the bytes. The codec checks the length before allocating. The receiving node verifies the complete digest and writes the object atomically before adding it to the local index. A persistent Ed25519 identity gives a restarted node the same peer ID. It is separate from the Solochain node and wallet keys.

## Storage and limits

Small immutable objects are files named by digest. A node checks its stored objects and rebuilds the byte and object counts when it opens the store. A filesystem lock gives the store one writer at a time. An object already present consumes its original allocation only. A file whose bytes change while it is served is rejected and its local advertisement is withdrawn. Admission and transfer limits apply before an object is accepted.

| Limit | Development defaults |
| --- | --- |
| Content size | 1 MiB per object, configurable downward |
| Content storage | 32 MiB of object bytes and 256 objects per store, configurable |
| Connections and transfer streams | 16 established connections, one per peer, and four request-response streams per connection |
| Pull and discovery | One active pull, up to 16 candidate providers per lookup, four pending application announcements, and five-second query and request timeouts |
| Operator input | Up to 16 bootstrap addresses and 32 requested replicas. Fetch timeout defaults to 30 seconds. |

Files suit the bounded store because digest lookup maps directly to a path. SQLite is a candidate for a future local metadata index that needs transactional updates and queries. RocksDB is a candidate for sustained key-value ingestion at higher scale. The choice between database engines depends on future index workloads and Windows build costs. [SQLite use cases](https://www.sqlite.org/whentouse.html) · [RocksDB overview](https://github.com/meta/rocksdb/wiki/RocksDB-Overview)

A replica pulls the content IDs specified by its operator and advertises verified copies. Discovery and reconnect attempts run on a bounded polling interval. If a provider is unavailable, the replica tries other discovered providers and retries later. DHT records can outlive a peer connection. The default listener is loopback. This development prototype supports whole-object transfers over TCP. Browser transports, NAT traversal, automatic replica assignment, and bandwidth shaping are future work.

## Run on native Windows

From the repository root in an x64 Developer PowerShell:

```powershell
Set-Location .\crates\resource-node
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
& $cargo +1.100.1-x86_64-pc-windows-msvc build --locked -j 2
& $cargo +1.100.1-x86_64-pc-windows-msvc test --locked -j 2
$node = (Resolve-Path .\target\debug\resource-node.exe).Path
```

In a first terminal, create a fresh store and start a seed node. The `add` command prints the digest. The node logs its bootstrapping address as `LISTEN …/p2p/…`.

```powershell
$root = Join-Path $env:TEMP ('anonchamed-p2p-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$source = Join-Path $root 'original.txt'
'Phase 3 resource node' | Set-Content -LiteralPath $source
$id = & $node --data-dir (Join-Path $root 'seed') add $source
$id
$root
& $node --data-dir (Join-Path $root 'seed') serve --listen /ip4/127.0.0.1/tcp/44101
```

In a second terminal, set `$node`, `$root`, and `$id` to the values from the first terminal. Set `$seedAddress` to the complete listen address printed by the seed.

```powershell
& $node --data-dir (Join-Path $root 'replica') serve --listen /ip4/127.0.0.1/tcp/44102 --bootstrap $seedAddress --replicate $id
```

Wait for `STORED` and stop the seed with Ctrl+C. In a third terminal, use the same `$node`, `$root`, and `$id` and set `$replicaAddress` to the complete address printed by the replica.

```powershell
$output = Join-Path $root 'downloaded.txt'
& $node --data-dir (Join-Path $root 'reader') fetch --bootstrap $replicaAddress $id $output
(Get-FileHash -Algorithm SHA256 -LiteralPath $output).Hash.ToLowerInvariant() -eq $id
```

The [integration test](../../crates/resource-node/tests/replication.rs) also starts with a bootstrap peer that holds no object, verifies discovery of a different provider, checks that fetch times out while the source is offline, then confirms retrieval from the replica after recovery. It checks a final cache-only read after the network processes stop.

The `registration-proof` and `verify-retrieval` commands support the [development economy integration](../economics/RESOURCE_ECONOMY.md). Direct verification always contacts the registered peer and checks the expected content size and digest.
