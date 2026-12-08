# FRAME foundations

The Phase 2 exercise adds an account counter to the existing Template pallet. The node executes the runtime containing this pallet when it applies a block. The runtime assigns Template pallet index 7. The new `increment_counter` dispatchable is call index 2. Template call indexes 0 and 1 and the existing `Something` storage item keep their original behavior. [Pallet source](../../blockchain/pallets/template/src/lib.rs)

The extrinsic carries the call and signed transaction data. On dispatch, `ensure_signed` obtains the account from the origin. `CounterByAccount` stores a single `u32` per participating account and reads a missing entry as zero. `try_mutate` commits the increment only if checked arithmetic succeeds. A successful increment emits `CounterIncremented`. An overflow returns `StorageOverflow` and leaves that account's counter intact. The runtime version is now 101 so clients can identify the updated metadata. The signed transaction format version is 1.

Dispatch weight accounts for execution time and proof size. The exercise declares a provisional development weight of 20,000,000 reference-time units, a 4,096-byte proof estimate, and the runtime database weight for one read and one write. The benchmark test checks the benchmark scenario and its result. Release calibration requires actual benchmark measurements. The exercise adds one persistent entry per participating account, so a production feature would need a reviewed state-growth policy. [Weight declarations](../../blockchain/pallets/template/src/weights.rs)

## Development currency parameters

The built-in chain specs expose the display symbol `UNIT`, 12 decimals, and SS58 prefix 42. The runtime derives unit denominations from `TOKEN_DECIMALS`. Its existential deposit is 1,000,000,000 base units, and `TransactionByteFee` defaults to one base unit per encoded byte. The runtime adds separate weight-based and base fees to the length fee. The development genesis presets endow each funded account with `1 << 60` base units.

The export command writes a chain spec whose `properties.tokenSymbol` controls the display symbol on clients. For a fresh chain, set initial account allocations under `genesis.runtimeGenesis.patch.balances.balances` and load the result with `--chain <json-path>`. Those values are integer base units. To change runtime economics, update the runtime constants and compile the runtime used by the chain. Match the displayed decimal precision to the runtime denomination when exporting a spec for clients.

## Validator selection review

The local presets supply Aura and GRANDPA authorities at genesis. This makes local consensus predictable while validator membership is being studied. A later authority-managed testnet could add FRAME Session with a bounded list controlled by an agreed governance mechanism. It would exercise session key rotation and validator-set handoff while membership still depends on that governance mechanism. [FRAME Session](https://paritytech.github.io/polkadot-sdk/master/pallet_session/index.html)

An open staking design would use FRAME Staking with Session and a bounded election provider. This adds stake-based entry and rotation, along with requirements for minimum participation, election fallback, issuance and rewards, and evidence-based slashing. Review early operator and stake concentration, unbonding, genesis distribution, authority key rotation, and GRANDPA liveness after authority changes before selecting a design. Validator economics and resource provider staking have separate eligibility and risk models. [FRAME Staking](https://paritytech.github.io/polkadot-sdk/master/pallet_staking/index.html) · [Election provider interfaces](https://paritytech.github.io/polkadot-sdk/master/frame_election_provider_support/index.html)

## Run the checks

Use the [Windows build environment](WINDOWS_SETUP.md) and run the following from `blockchain/`:

```powershell
cargo +1.100.1-x86_64-pc-windows-msvc test --locked --release -p pallet-template --features runtime-benchmarks -j 2
cargo +1.100.1-x86_64-pc-windows-msvc build --locked --release -p solochain-template-node -j 2
```

Start a fresh [local development chain](BUILD_AND_RUN.md) on port 9944. From a second terminal at `blockchain/`, run the integration test using its isolated client dependency:

```powershell
$client = Join-Path $env:TEMP ('anonchamed-counter-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $client | Out-Null
npm.cmd install --prefix $client --ignore-scripts --no-audit --no-fund @polkadot/api@17.0.2
Copy-Item .\tests\phase2-counter.mjs $client
node (Join-Path $client 'phase2-counter.mjs')
```

The test starts with both counters at zero and expects Alice to finish at 2 and Bob at 1. It checks metadata, fee configuration, successful finalized extrinsics, and the event containing the account and new value.
