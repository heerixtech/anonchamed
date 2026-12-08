# Desktop resource node

The operator console lives in `apps/node-desktop`. It uses Tauri 2 with a Svelte and TypeScript frontend. The Rust backend runs the existing resource node library in the same process. The application can import files, serve resources, pull configured replicas, and inspect the local settlement chain.

## Operator workflow

1. Open **Node settings** and choose the listen multiaddress, bootstrap peers, optional replica digests, and limits. The default listen address is `/ip4/127.0.0.1/tcp/0`, which selects a free loopback port. Choose a reachable IP/TCP address to serve other machines. Bootstrap peers include their `/p2p/<peer-id>` suffix.
2. In **Overview**, import a file up to 1 MiB while the node is stopped. The store verifies its SHA-256 digest. Confirm the object is appropriate for sharing before starting the node. The resource protocol serves objects to peers that know their digest.
3. Select **Start node**. The view shows the current listen address, peer ID, connected peers, verified storage, and TCP byte counts. The counts start at zero for each session and cover this node’s P2P connections.
4. Select **Stop node** before changing settings or importing more files. A normal application exit also requests shutdown. Stopping releases the network listener and the resource-store lock. On-chain obligations can continue after shutdown.
5. In **Contracts & rewards**, specify the local chain’s WebSocket port. Read provider stake and accepted contract count, look up a storage contract or open payment channel by its ID, and inspect recent finalized storage payouts.

The native app stores settings and resources in its per-user application data directory. The exact resource directory is visible in Node settings. The desktop backend owns the settings and resource locks, has no arbitrary filesystem input, and exposes only its operator commands to the local webview. The resource node identity stays in the resource store and the app can show its public key. Use the existing [wallet and registration workflow](../economics/RESOURCE_ECONOMY.md) to register that key. Stop the desktop resource node before running `registration-proof` against the same directory.

## Limits and verification

- Storage is capped at the operator’s configured quota, 256 objects, and 1 MiB per object. The store checks object digests on startup and when it serves or accepts content. It refuses a quota change below the data already stored.
- Upload and download have independent limits. The node meters each direction at the libp2p TCP stream, including protocol negotiation, Noise, and multiplexing bytes. All managed P2P connections share their corresponding 100 ms allowance. The meter excludes the bytes in IP/TCP headers, retransmissions, kernel buffering, and other applications’ connections.
- The desktop resource network uses direct connections. The separate [PWA onion route](PRIVACY.md) covers social reads and writes.
- The rewards panel reads the local RPC’s finalized state. It matches the public node key to its provider account, then shows settlements for that account from up to 24 recent finalized blocks. It shows escrow and paid amounts for an open channel where that account is the payee. Closed channels and earlier payouts are outside the display window. Finality here relies on the selected local RPC server. Storage payouts use the development verifier’s attestation.

## Build and package

Use Node.js 22, the pinned Rust 1.100.1 toolchain, and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). On Windows use the [native MSVC environment](WINDOWS_SETUP.md) and an installed WebView2 runtime. In `apps/node-desktop`:

```powershell
npm.cmd ci
npm.cmd run check
npm.cmd run tauri -- dev
```

The following command builds an unsigned Windows development installer for the current user. The native app and installer are written under `src-tauri/target/debug/`.

```powershell
npm.cmd run tauri -- build --debug --bundles nsis --ci --no-sign -- --locked
```

On native Linux and macOS use `npm ci` and `npm run tauri -- build --ci --no-sign -- --locked` after installing the platform prerequisites. The platform configuration chooses DEB and AppImage on Linux, and an app bundle and DMG on macOS. Windows defaults to NSIS. The [desktop packaging workflow](../../.github/workflows/desktop-packaging.yml) builds Windows x64, Linux x64, and macOS arm64 and x64 artifacts on native runners. Release distribution requires platform signing and, for macOS distribution, notarization.

### Test with the development chain

Start a fresh [development chain](BUILD_AND_RUN.md) with local RPC. The Windows packaged webview uses the `http://tauri.localhost` origin. For an explicit RPC origin allowlist include that origin on Windows or use the local origin of the native webview on the target platform. Browser development at port 1420 uses `http://127.0.0.1:1420`. The RPC endpoint in the console accepts numeric IPv4 loopback WebSocket addresses only.

Use the resource directory displayed in the console to prepare the registration proof and submit it from a wallet on the local chain. The [resource economy integration commands](../economics/RESOURCE_ECONOMY.md) demonstrate offering, accepting, retrieving, and settling a test storage contract. After finality, read the chain in the console to see the accepted contract or recent payout.
