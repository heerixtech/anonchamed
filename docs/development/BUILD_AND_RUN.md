# Run the local Solochain

Build the release node using the [Windows setup](WINDOWS_SETUP.md). Run the following examples from `blockchain/` in PowerShell. Use the built-in accounts on these local chains only.

## Single-node development chain

```powershell
$node = (Resolve-Path .\target\release\solochain-template-node.exe).Path
& $node --version
& $node export-chain-spec --chain dev
& $node --dev --rpc-port 9944 --rpc-methods safe --listen-addr /ip4/127.0.0.1/tcp/30333 --no-telemetry --no-mdns --no-prometheus
```

The development preset funds Alice and Bob, starts Alice as the authority, and sets Alice as sudo. Keep the node running while querying it from another terminal:

```powershell
function Invoke-ChainRpc([int]$Port, [string]$Method, [object[]]$Arguments = @()) {
    $body = @{ jsonrpc = '2.0'; id = 1; method = $Method; params = $Arguments } |
        ConvertTo-Json -Depth 5 -Compress
    $response = Invoke-RestMethod "http://127.0.0.1:$Port" -Method Post -ContentType 'application/json' -Body $body
    if ($response.error) { throw $response.error.message }
    $response.result
}

Invoke-ChainRpc 9944 'chain_getBlockHash' @(0)
Invoke-ChainRpc 9944 'chain_getHeader'
$finalized = Invoke-ChainRpc 9944 'chain_getFinalizedHead'
Invoke-ChainRpc 9944 'chain_getHeader' @($finalized)
Invoke-ChainRpc 9944 'state_getMetadata'
```

The header's `number` is hexadecimal. Its `stateRoot` commits to the resulting state. A block hash identifies the header, while the finalized head points to the latest block finalized by GRANDPA.

For a transfer, connect a metadata-aware client to `ws://127.0.0.1:9944`. Phase 1 used `@polkadot/api@17.0.2` in a temporary Node.js environment. Use an sr25519 keyring with `//Alice` and `//Bob`, read both balances through `api.query.system.account`, and use `api.tx.balances.transferKeepAlive(bob.address, 1_000_000_000_000n)`. Call `paymentInfo(alice)` for the estimate and `signAndSend(alice, callback)` to submit and watch the transaction. At finalization, check `system.ExtrinsicSuccess`, `balances.Transfer`, and `transactionPayment.TransactionFeePaid`. Query both balances at the finalized block and account for the transfer and actual fee. [Polkadot.js transaction API](https://polkadot.js.org/docs/api/start/api.tx/)

## Two local validators

Stop the dev node so Alice can use its ports. Create a fresh temporary directory and separate P2P identity files:

```powershell
$root = Join-Path $env:TEMP ('anonchamed-local-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$aliceKey = Join-Path $root 'alice-network-key'
$bobKey = Join-Path $root 'bob-network-key'
& $node key generate-node-key --file $aliceKey
& $node key generate-node-key --file $bobKey
```

Run Alice from one terminal. The local `--force-authoring` flag allows Alice to continue authoring while Bob is offline so the restart exercise has blocks to catch up on.

```powershell
& $node --chain local --alice --validator --force-authoring --node-key-file $aliceKey --base-path (Join-Path $root 'alice') --rpc-port 9944 --rpc-methods safe --listen-addr /ip4/127.0.0.1/tcp/30333 --no-telemetry --no-mdns --no-prometheus
```

In another terminal, use the same values for `$node`, `$root`, and `$bobKey`. Query Alice's public peer ID and configure it as Bob's bootnode:

```powershell
$peer = Invoke-ChainRpc 9944 'system_localPeerId'
& $node --chain local --bob --validator --node-key-file $bobKey --base-path (Join-Path $root 'bob') --rpc-port 9945 --rpc-methods safe --listen-addr /ip4/127.0.0.1/tcp/30334 --bootnodes "/ip4/127.0.0.1/tcp/30333/p2p/$peer" --no-telemetry --no-mdns --no-prometheus
```

Use `system_health` on both ports to check peer counts. Compare genesis hashes and the block hash at a height both nodes report as finalized. Stop Bob, observe Alice's best height advance, then restart Bob with the same base path and network key. Confirm that both nodes agree on a finalized block after Bob rejoins. Stop both processes when finished.
