# Phase 6 privacy prototype

The PWA can read and publish signed social objects through a local gateway to a Tor v3 onion service. The gateway accepts a single onion destination at startup. The browser can opt in to **Use onion gateways only** in Network nodes. Existing configurations retain their direct routing preference until changed. The chain continues to settle transparent resource contracts and vouchers.

## Routing decision

| Protocol | Assessment |
| --- | --- |
| Tor v3 onion services | Selected for this prototype. An onion hostname authenticates a service key. The client and the service establish circuits to a rendezvous relay within Tor. The project can use the Tor implementation with a fixed HTTP API and keep its overlay, directory, and cryptography outside Anonchamed. [Tor rendezvous specification](https://spec.torproject.org/rend-spec/rendezvous-protocol.html) |
| I2P | Its routers build independent inbound and outbound tunnels and rank peers locally. It could serve an internal application overlay, but it would add a second router stack and introduce different peer selection and tunnel management to test. [I2P peer selection](https://i2p.net/en/docs/overview/peer-selection/) |

The client establishes layered circuit encryption with a guard, intermediaries, and a final rendezvous role. The service has its own guard and path. Tor owns circuit key negotiation and cell processing, including forward secrecy from ephemeral circuit handshakes and protocol-level integrity. Anonchamed keeps its signed objects content-addressed. Retransmitting identical bytes produces the same content ID, and replaying a signed object creates no second object. An object can still persist on other replicas after being hidden or expired in the app. [Tor circuit specification](https://spec.torproject.org/tor-spec/creating-circuits.html)

The loopback gateway accepts only the social index, digest-addressed object reads, and object uploads. Its route marker is local. It forwards no caller headers and sets a fixed Origin on writes. It delegates the onion hostname to SOCKS5 and binds the browser listener and SOCKS address to numeric loopback. It rejects foreign browser origins, mismatched HTTP Host values, queries, and unsupported methods. Requests use a 20-second deadline, a bounded response size, and up to 12 concurrent upstream operations. The PWA verifies content hashes and social signatures as before. It checks the local route marker before each onion request, selects only configured onion peers in onion-only mode, and aborts pending network calls when the peer selection changes.

The gateway gives each process an independent SOCKS authentication tag. Configure a dedicated Tor SOCKS port with `IsolateSOCKSAuth OnionTrafficOnly`. Tor can reuse a circuit for requests from that gateway. `MaxCircuitDirtiness` configures when Tor stops attaching new streams to older circuits. Active streams can survive that age. The gateway keeps the same isolation tag through its lifetime, so it does not promise a separate circuit per browser profile, thread, or post. [Tor SOCKS extensions](https://spec.torproject.org/socks-extensions.html) · [Tor circuit reuse specification](https://spec.torproject.org/path-spec/when-we-build.html)

## Running the prototype

Use the existing [resource node](RESOURCE_NETWORK.md) and [PWA](SOCIAL_APP.md) build steps. Obtain `tor` and `tor-gencert` from the official Expert Bundle and verify the downloaded archive using its detached signature and the independently checked Tor Browser Developers fingerprint. The automated test below uses both executables. The gateway itself requires a running Tor client. [Tor Expert Bundle](https://www.torproject.org/download/tor/) · [Signature verification](https://support.torproject.org/tor-browser/getting-started/verifying-tor-browser/)

Run the isolated topology from the repository root. Python 3.10 or newer and Node.js 22 are sufficient for the test harness. Supply absolute executable paths.

```powershell
python crates/resource-node/tests/onion_network.py `
  --tor "C:\path\to\tor.exe" `
  --gencert "C:\path\to\tor-gencert.exe" `
  --node "$PWD\crates\resource-node\target\debug\resource-node.exe"
```

The harness creates one private authority and six non-exit relays by default. It checks a successful signed post, index read, object round trip, wallet field rejection, and failure after stopping the Tor client while the direct backend remains reachable. It checks the client control socket for a built rendezvous circuit with distinct relay identities. Each process is started and stopped by the harness. The printed temporary directory retains logs and disposable local test keys for diagnosis. Testing mode relaxes Tor directory and subnet rules for the loopback topology. Use those settings only in the harness.

### React browser rehearsal

Build the production PWA with `npm.cmd --prefix apps/web run build`. Use absolute paths for a local Playwright Core module and Chrome executable. Stop any web preview on port 4173 before starting the harness.

```powershell
python crates/resource-node/tests/onion_network.py `
  --tor "C:\path\to\tor.exe" `
  --gencert "C:\path\to\tor-gencert.exe" `
  --node "$PWD\crates\resource-node\target\debug\resource-node.exe" `
  --relays 8 `
  --web-build "$PWD\apps\web\build" `
  --browser-module "C:\path\to\node_modules\playwright-core" `
  --chrome "C:\Program Files\Google\Chrome\Application\chrome.exe"
```

The optional browser check starts a temporary loopback static server. Two fresh Chrome profiles configure the direct resource endpoint and enable onion-only mode. The first profile publishes a signed thread with a WebP attachment. The second downloads and renders the image and sends a signed reply. The test stops the Tor client, then stops its loopback gateway. Both outages must produce a sync failure while the backend remains reachable and browser request observation records zero requests to it.

An operator can use a separately configured Tor instance for the onion service. Bind the resource node to loopback so the Tor daemon can reach its HTTP API.

```powershell
resource-node --data-dir .\social-onion serve --http-listen 127.0.0.1:4111 --web-origin http://anonchamed.invalid
```

Service Tor configuration with an absolute, protected data directory and onion key directory:

```text
DataDirectory C:/tor-local/anonchamed-service
SocksPort 0
ClientOnly 1
HiddenServiceDir C:/tor-local/anonchamed-onion
HiddenServicePort 80 127.0.0.1:4111
```

Use a separate Tor client configuration on the reader or publisher device:

```text
DataDirectory C:/tor-local/anonchamed-client
ClientOnly 1
SocksPort 127.0.0.1:9151 IsolateSOCKSAuth OnionTrafficOnly
MaxCircuitDirtiness 600
```

After starting both Tor processes, read the onion hostname from the onion service directory. Share the expected hostname through a trusted channel. Set `$onion` to that hostname on the device hosting the bridge. The following example reads it from the service directory when both processes are on the same development machine.

```powershell
$onion = (Get-Content 'C:\tor-local\anonchamed-onion\hostname').Trim()
resource-node onion-gateway --http-listen 127.0.0.1:4811 --socks 127.0.0.1:9151 --onion $onion --web-origin http://127.0.0.1:4173
```

Serve the PWA at `http://127.0.0.1:4173`. In Network nodes, add `http://127.0.0.1:4811` as a local Tor onion gateway and enable **Use onion gateways only**. Publishing additionally requires opting in for that gateway. Use a different local port for each configured onion service. The route marker identifies the expected local API and relies on a trusted process at the configured loopback address. A network marker cannot prove that local code is trustworthy.

## Threat analysis

| Exposure | Mitigation and residual risk |
| --- | --- |
| Reader or publisher IP | The Tor guards know their connecting peers. A correctly configured onion service receives the social HTTP request without the caller's IP. Timing and size remain observable. An observer who sees both sides or controls useful relays may correlate traffic. Browser traffic outside the configured social API follows the browser's own network settings. |
| Relay control and availability | No public exit is needed. Independent operators, hosting providers, and network paths reduce shared control in a real deployment. The prototype uses distinct relay keys on one development machine and provides no evidence of operator independence, global anonymity, or public-network performance. |
| Public social data | The resource operator sees the full signed record and can store or redistribute it. Author keys link actions within one thread. Text, image contents, timestamps, posting patterns, and shared digests can link accounts across routes or reveal personal information. Directly distributing the same records can expose connections between routes. |
| Endpoint and browser integrity | The browser origin, operating system, local bridge, Tor binary, and configured onion hostname are trusted. Local malware, hostile extensions, or a compromised PWA can read local data or make different network requests. PWA settings apply only to its social traffic. A malicious resource operator may withhold, reorder, or replay authentic records. |
| Untrusted publishers | The local Origin check limits writes from other browser origins. Any native client that reaches the configured service can send the fixed service Origin. Valid social signatures identify signing keys. The operator still needs bounded storage and moderation to handle floods of new keys. |
| Wallet and resource identities | Wallet signing takes place in a separate chain workflow. The PWA creates its own random device seed and derives thread keys. The resource node and Tor daemon have separate local keys. Social object validators reject unsupported structured fields including wallet addresses and payment receipts. A user can still disclose wallet data in free text or media. Correlated timing can link a purchase to a later publish. |

## Private payment design review

| Mechanism | Fit and trade-offs |
| --- | --- |
| Current cumulative settlement channel | Supports small repeated off-chain increments with one public settlement. Reusing channel and wallet identifiers makes claims linkable, and funding, payouts, and refunds expose wallet activity. Its signed cumulative totals and expiry provide straightforward replay and refund handling. [Resource economy](../economics/RESOURCE_ECONOMY.md) |
| Blind authorization with Privacy Pass | Blind issuance can separate entitlement issuance from use for scoped services such as an upload quota. The deployment model determines which issuer, attester, and origin can correlate identities or timing. An origin enforcing one-time use needs atomic spent-token storage scoped to the redemption context. A token can authorize service usage. Transferable value, escrow, refunds, and provider payouts would require a separate settlement design. [Privacy Pass architecture](https://www.rfc-editor.org/info/rfc9576/) · [Issuance protocols](https://www.rfc-editor.org/rfc/rfc9578.html) |
| Orchard-style shielded settlement | A reference for private transfer using note commitments, zero-knowledge proofs, and nullifiers for double-spend detection. Adopting a shielded pool for the native unit would require a vetted implementation, proof verification and runtime weights, wallets and note scanning, supply conservation tests, migration design, and independent review. Deposits, withdrawals, timing, and small anonymity sets can expose relationships. Proof and state costs can dominate small payments. [Orchard specification](https://zips.z.cash/zip-0224) |

Privacy Pass is the candidate for a future service-authorization experiment. A private micropayment design must also account for fixed denominations or batching, pool liquidity, redemption replay, fees, dust, provider incentives, and irrecoverable value loss. The current evaluation makes no changes to the runtime or to native payment settlement.
