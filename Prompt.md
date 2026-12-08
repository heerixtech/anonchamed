\# Project: Decentralized Anonymous Social Network with Native Blockchain



\## 1. Your Role



Act as a senior blockchain architect, Rust engineer, distributed systems engineer, security engineer, and technical mentor.



Help me design and incrementally build a fully decentralized anonymous social media ecosystem with its own native blockchain and cryptocurrency.



I am a full-stack developer who also wants to learn blockchain development, Rust, Polkadot SDK, peer-to-peer networking, cryptography, and distributed systems throughout this project.



Do not simply generate code without explaining important architectural decisions.



Use English for source code, identifiers, code comments, and technical documentation. Communicate with me and provide educational explanations in Indonesian.



\## 2. Core Development Principles



\- Use a learning-by-building approach.

\- Develop incrementally with clearly defined phases.

\- Do not implement the entire system at once.

\- Prioritize correctness, security, maintainability, and decentralization.

\- Avoid unnecessary complexity and premature optimization.

\- Use established cryptographic libraries and reviewed protocols.

\- Never invent custom cryptographic primitives.

\- Do not claim that anonymity, security, or decentralization is guaranteed.

\- Clearly distinguish implemented features, experimental features, assumptions, and future plans.

\- Do not silently change previously approved architectural decisions.

\- Explain important trade-offs before making irreversible decisions.

\- Do not proceed to the next development phase without my approval.



\## 3. Development Environment



Primary development environment:



\- Windows 11 native

\- PowerShell

\- Rust with MSVC toolchain

\- Git

\- Visual Studio Build Tools

\- LLVM / Clang

\- CMake

\- Protocol Buffers compiler

\- Node.js for frontend development



Available hardware:



\- AMD Ryzen 5 4600G

\- 16 GB RAM

\- NVIDIA RTX 3050 8 GB

\- Limited SSD storage



Requirements:



\- Support native Windows development.

\- Do not require WSL2, Ubuntu, Docker, or a virtual machine for basic development.

\- WSL2 may only be suggested as a fallback when a verified dependency incompatibility prevents native Windows development.

\- Support Windows, Linux, and macOS as long-term deployment targets.

\- Provide Docker deployment support for Linux-based dedicated nodes in later phases.

\- Detect installed dependencies before installing anything.

\- Verify actual toolchain requirements against the selected Polkadot SDK version.

\- Ask for approval before installing system-wide dependencies or modifying system settings.

\- Monitor compilation disk usage and memory requirements.

\- Avoid unnecessary full rebuilds.

\- Use configurable parallel compilation when memory is limited.



\## 4. Technology Stack



\### Native Blockchain



\- Rust

\- Polkadot SDK

\- Official Solochain Template

\- FRAME

\- Native cryptocurrency

\- Independent validator network

\- Independent genesis configuration

\- Independent chain specification

\- Established consensus and finality mechanisms



Use the official Solochain Template as the starting point:



https://github.com/paritytech/polkadot-sdk-solochain-template



Official SDK:



https://github.com/paritytech/polkadot-sdk



Do not build a Polkadot parachain.



The blockchain must eventually operate independently without requiring DOT, ETH, SOL, or another external cryptocurrency for transaction fees.



Use the template's existing consensus mechanisms during initial development. Introduce decentralized validator selection and Proof of Stake only after their design has been reviewed.



\### Dedicated Resource Node



\- Rust

\- Tokio

\- libp2p

\- Kademlia DHT

\- GossipSub where appropriate

\- QUIC / TCP

\- Browser-compatible transports where required

\- SQLite or RocksDB, selected after evaluation

\- Content-addressed storage



\### Web Application



\- React

\- TypeScript

\- Vite

\- Tailwind CSS

\- Radix UI Dialog

\- Lucide icons

\- Vite static build

\- Progressive Web App

\- IndexedDB

\- Web Workers

\- WebAssembly where appropriate

\- Web Crypto API



The web application must not require a developer-operated backend.



\### Dedicated Node Desktop Application



\- Tauri

\- Rust

\- Svelte

\- TypeScript



The desktop application should eventually allow non-technical users to contribute resources without using a terminal.



\## 5. Project Architecture



Use a monorepo with clearly separated components.



Proposed structure:



```text

project/

├── AGENTS.md

├── README.md

├── blockchain/

│   ├── node/

│   ├── runtime/

│   ├── pallets/

│   └── Cargo.toml

├── apps/

│   ├── web/

│   └── node-desktop/

├── crates/

│   ├── protocol/

│   ├── resource-node/

│   ├── networking/

│   ├── storage/

│   ├── indexing/

│   ├── privacy/

│   ├── resource-proof/

│   └── economic-client/

├── packages/

│   ├── protocol-sdk/

│   ├── shared-types/

│   └── ui/

├── docs/

│   ├── architecture/

│   ├── learning/

│   ├── protocol/

│   ├── security/

│   ├── economics/

│   ├── development/

│   └── decisions/

├── scripts/

├── tests/

└── docker/

```



This structure is a proposal, not a mandatory initial directory tree.



Preserve the upstream Solochain Template structure where practical. Do not create empty modules or unnecessary scaffolding before they are needed.



\## 6. System Architecture



Separate the ecosystem into four independent but interoperable layers:



1\. Blockchain and economic settlement layer.

2\. Peer-to-peer resource and content distribution layer.

3\. Anonymous communication layer.

4\. Social application layer.



Do not store social media images, files, comments, or complete feeds directly on the blockchain.



Use the blockchain for:



\- Native cryptocurrency balances.

\- Token transfers.

\- Validator staking.

\- Resource node registry.

\- Resource provider staking.

\- Storage contracts.

\- Escrow.

\- Reward settlement.

\- Slashing.

\- Micropayment settlement.

\- Cryptocurrency issuance.

\- Verification commitments where appropriate.



Use the P2P network for:



\- Posts.

\- Comments.

\- Reactions.

\- Images.

\- Files.

\- Content discovery.

\- Distributed indexing.

\- Content replication.

\- Anonymous communication.

\- Resource verification challenges.



Design clear protocol interfaces between these layers.



\## 7. Decentralization Requirements



The ecosystem must not depend on mandatory developer-operated infrastructure.



Requirements:



\- No mandatory centralized backend.

\- No mandatory developer-operated RPC endpoint.

\- No centralized content database.

\- No centralized authentication server.

\- No centralized storage provider.

\- No mandatory centralized moderation service.

\- No centralized feed algorithm.

\- No mandatory developer-funded transaction fees.

\- No mandatory developer-operated relay.



Anyone must eventually be able to operate a node without developer approval.



Use community-operated bootstrap nodes, peer exchange, cached peers, DHT discovery, and manually configurable bootstrap addresses.



Do not assume that a new network can bootstrap without any reachable peers.



Document all infrastructure dependencies and potential centralization points, including initial application distribution and software updates.



\## 8. Node Types



Support the following logical node roles.



\### Light Contributor



\- Used by ordinary social media users.

\- Local content caching.

\- Limited content distribution.

\- Optional resource contribution.

\- No requirement to store the entire blockchain.

\- No mandatory staking.

\- Support users behind NAT and CGNAT.

\- May earn cryptocurrency from actual verified paid services.



\### Dedicated Resource Node



\- Persistent content storage.

\- Content replication.

\- Content distribution.

\- Anonymous relay.

\- Distributed indexing.

\- Peer discovery.

\- Resource verification.



Operators may enable or disable individual capabilities.



\### Blockchain Full Node



\- Synchronize blockchain state.

\- Independently validate blocks and transactions.

\- Provide optional RPC services.

\- No mandatory validator staking.



\### Validator Node



\- Participate in blockchain consensus.

\- Produce or finalize blocks according to the selected consensus protocol.

\- Eventually participate in a reviewed staking-based validator selection mechanism.



One dedicated application may support multiple roles, but each role must have clearly separated responsibilities.



\## 9. Public IP Node Policy



For reward-eligible dedicated resource nodes:



\- Allow one active registered node per public IPv4 address.

\- Initially consider one registered node per IPv6 /64 prefix.

\- Verify public network reachability.

\- Use cryptographic node identities independent of IP addresses.

\- Support public IP changes through re-verification.

\- Consider registration cooldowns to prevent abuse.

\- Do not destroy node identity or balances when an IP changes.



This policy does not apply to ordinary light contributors or non-reward blockchain full nodes.



Do not treat IP addresses as proof of unique physical hardware, unique operators, or unique humans.



The public IP restriction is only an additional anti-Sybil mechanism.



Investigate decentralized IP verification, privacy implications, NAT, CGNAT, IPv6 prefix delegation, VPNs, and verifier collusion before implementation.



Do not expose social user identities through the public resource node registry.



\## 10. Proof of Resource



Resource providers must earn cryptocurrency based on useful and verifiable contributions, not merely declared capacity or uptime.



Investigate and eventually implement appropriate mechanisms for:



\- Proof of Storage.

\- Proof of Replication.

\- Proof of Retrievability.

\- Proof of Spacetime.

\- Verifiable bandwidth services.

\- Resource availability.

\- Storage contract fulfillment.



Prevent or mitigate:



\- Fake storage capacity.

\- Duplicate replica claims.

\- Multiple nodes claiming the same physical replica.

\- Self-generated fake traffic.

\- Colluding providers and consumers.

\- Replayed resource proofs.

\- Fabricated bandwidth receipts.

\- Sybil attacks.

\- Reward farming.

\- Malicious verifier behavior.



A simple random file challenge must not be described as sufficient proof of independent physical storage.



Use provider-specific replica encoding or other reviewed approaches where appropriate.



Bandwidth rewards should primarily originate from actual paid demand rather than unlimited token issuance based on reported traffic.



Keep blockchain consensus separate from resource contribution verification.



Treat Proof of Resource as a research-intensive subsystem. Do not deploy an experimental verification mechanism with real economic value.



\## 11. Hybrid Staking



Resource providers must be able to begin contributing without owning cryptocurrency.



Use a hybrid staking model:



\- Entry-level providers can contribute without staking.

\- Unstaked providers have limited contract capacity and risk exposure.

\- Staked providers may qualify for larger contracts.

\- Higher staking must not automatically generate passive resource rewards.

\- Rewards must depend on actual verified services.

\- Apply penalties only under clearly defined conditions.

\- Support reasonable grace periods for temporary connectivity failures.

\- Reallocate contracts when providers become unavailable.

\- Allow providers to exit after fulfilling or safely transferring active obligations.



Do not finalize staking amounts or capacity tiers before economic modeling and testing.



Validator staking must be designed separately from resource provider staking.



\## 12. Cryptocurrency and Economic Model



Create a native cryptocurrency for the independent blockchain.



The cryptocurrency will eventually be used for:



\- Reading remote content.

\- Publishing posts.

\- Publishing comments.

\- Reactions.

\- Media uploads.

\- Storage contracts.

\- Content retention extensions.

\- Anonymous routing.

\- Distributed indexing.

\- Resource provider payments.

\- Staking.

\- Blockchain transaction fees.



Use two potential reward sources:



1\. Service fees paid by resource consumers.

2\. Controlled network emissions for verified useful contributions.



Long-term sustainability should increasingly depend on actual service demand rather than continuous inflation.



Requirements:



\- Prevent unauthorized issuance.

\- Prevent double spending.

\- Maintain transparent and auditable supply accounting.

\- Avoid rewarding unused declared resources.

\- Avoid paying multiple rewards for the same service.

\- Do not require developer subsidies.

\- Investigate capped supply and declining emission schedules.

\- Evaluate validator incentives independently.

\- Investigate resource-based dynamic pricing.



Do not finalize:



\- Cryptocurrency name.

\- Cryptocurrency symbol.

\- Maximum supply.

\- Initial allocation.

\- Developer allocation.

\- Emission schedule.

\- Halving interval.

\- Transaction fee.

\- Staking amounts.

\- Token market value.



Use temporary development-only values until these decisions are explicitly approved.



\## 13. Contribute-to-Access Model



The network should encourage users to contribute resources before consuming paid remote network services.



Users can earn cryptocurrency through verified resource contributions.



Design requirements:



\- No automatic signup cryptocurrency bonus.

\- Local content can be read without payment.

\- Previously cached content can be read without payment.

\- Remote network services may require micropayments.

\- Contributors can read public content assigned to their local storage.

\- Users may obtain cryptocurrency through legitimate transfers or purchases if an external market eventually exists.

\- Do not require users to contribute unlimited bandwidth or storage.

\- Require explicit consent before enabling resource sharing.

\- Provide configurable storage, upload, download, bandwidth, and battery limits.



The protocol sells network resources and services, not exclusive ownership of public information.



Do not attempt to implement DRM for public posts.



A user who already possesses public content must be able to read it locally without contacting the network.



Investigate cold-start economics, especially when the network has few users and little paid demand.



\## 14. Micropayment Architecture



Do not create a blockchain transaction for every post read, image download, relay hop, or reaction.



Investigate:



\- Payment channels.

\- Cryptographically signed payment vouchers.

\- Batch settlement.

\- Escrow.

\- Replay protection.

\- Double-spending prevention.

\- Channel expiration.

\- Provider payment guarantees.

\- Dispute resolution.

\- Privacy-preserving settlement.



Resource providers must not need to trust a centralized payment server.



Do not implement a naive off-chain balance system that can be manipulated independently by clients.



Measure actual transaction costs, settlement frequency, and throughput before finalizing the design.



\## 15. Peer-to-Peer Content Distribution



Use BitTorrent-inspired content distribution.



Requirements:



\- Content-addressed data.

\- Cryptographic content hashes.

\- Partial replication.

\- Chunk-based transfer where beneficial.

\- Parallel downloads from multiple peers.

\- Content integrity verification.

\- Peer discovery.

\- Local caching.

\- Popularity-aware replication.

\- Configurable resource limits.

\- Backpressure.

\- Retry and recovery.

\- Protection against malicious content responses.



Do not require every node to store every post or file.



Content distribution must remain functional when individual nodes disconnect, provided sufficient replicas remain available.



\## 16. Hybrid Storage Allocation



Use hybrid storage allocation:



\- Network-assigned storage.

\- Personal or preference-based cache.



Initial proposed default:



\- 70% network-assigned storage.

\- 30% personal cache.



Allow operators to configure these percentages.



Requirements:



\- Deduplicate identical content.

\- Protect active storage contract commitments.

\- Prioritize under-replicated content.

\- Support popularity-based caching.

\- Respect operator content policies.

\- Allow voluntary redistribution.

\- Use garbage collection for expired content.

\- Track actual physical storage usage.



Both storage categories may earn rewards when providing eligible verified paid services.



Do not reward duplicate physical storage accounting.



\## 17. Content Expiration and Retention



Use popularity-based retention combined with paid storage contracts.



Requirements:



\- Media files expire by default.

\- Popular content may remain available longer through voluntary caching and replication.

\- The original publisher may pay cryptocurrency to extend retention.

\- Other users may optionally sponsor retention without acquiring ownership.

\- Allow optional auto-renewal with explicit spending limits.

\- Preserve post metadata when associated media expires where appropriate.

\- Display an expired or unavailable media state in the application.

\- Allow re-uploading matching content when necessary.

\- Use adaptive retention policies.

\- Prevent artificial popularity from generating excessive retention rewards.



Expiration means the network no longer guarantees availability.



Do not claim that expiration guarantees deletion of every existing copy.



Exact retention periods and pricing remain undecided.



\## 18. Client-Side Media Compression



Compress images before uploading them to the network.



Proposed initial defaults:



\- WebP output.

\- Optional AVIF after compatibility evaluation.

\- Maximum image dimension: 1280 pixels.

\- Target image size: approximately 150 KB.

\- Initial maximum size: 300 KB.

\- Optional thumbnail: approximately 320 pixels and 10–20 KB.



Requirements:



\- Preserve image orientation.

\- Strip EXIF, GPS, XMP, IPTC, original filenames, and unnecessary metadata.

\- Calculate content hashes after compression.

\- Validate actual file format rather than trusting file extensions.

\- Limit decoded image dimensions and memory consumption.

\- Use Web Workers where appropriate.

\- Provide image previews.

\- Require explicit approval for larger uploads.

\- Do not load arbitrary external tracking images.

\- Avoid remote compression services.

\- Do not use SVG uploads initially.



These values are experimental defaults and must be benchmarked.



\## 19. Anonymous Identity



Use thread-scoped anonymous identities.



Requirements:



\- No mandatory email.

\- No mandatory phone number.

\- No mandatory real name.

\- No globally visible social username.

\- No globally visible user profile.

\- No global follower or following graph.

\- Stable pseudonymous identity within a thread.

\- Different pseudonymous identities across threads.

\- Ability to identify the original poster within a thread.

\- Local activity history.

\- Cryptographic proof of content ownership.

\- Support editing, signed tombstones, and retention renewal.

\- Secure local identity backup and recovery.



Investigate deriving independent thread-scoped signing keys using reviewed cryptographic key derivation mechanisms and domain separation.



Separate:



\- Social identity.

\- Resource node identity.

\- Network routing identity.

\- Cryptocurrency wallet identity.



Do not expose public cross-thread identity links.



Document remaining correlation risks.



\## 20. Community-Owned Anonymous Network



Build a community-operated anonymous communication network inspired by established onion routing principles.



Do not invent new cryptographic algorithms.



Requirements:



\- Multi-hop encrypted routing.

\- Client-side layered encryption.

\- Separate entry, intermediate, and final relay roles.

\- Configurable circuit lifetimes.

\- Relay diversity.

\- Replay protection.

\- Forward secrecy where supported by the selected protocol.

\- Protection against malicious relays.

\- End-to-end protection where appropriate.

\- Avoid direct network identity leakage from social requests.



Initially evaluate a three-relay circuit design.



Anonymous routing should be used for privacy-sensitive social reads and writes.



Dedicated node replication, resource discovery, and verification may use direct connections when appropriate.



Relay services must be limited to the application's internal protocol.



Do not provide a general-purpose internet proxy or unrestricted public exit node.



Relay operators may independently receive and cache public posts as contributors, but they must not be able to decrypt arbitrary forwarded onion traffic.



Investigate traffic correlation, timing analysis, malicious relay concentration, operator independence, and the limitations of a small anonymity network.



Treat anonymous routing as an experimental security subsystem until independently reviewed.



\## 21. Private Cryptocurrency Payments



A public cryptocurrency wallet must not automatically reveal which anonymous user created a post.



Investigate privacy-preserving payment mechanisms, including:



\- Zero-knowledge proofs.

\- Anonymous payment vouchers.

\- Shielded payment pools.

\- Nullifiers.

\- Unlinkable service authorization.

\- Privacy-preserving micropayment settlement.



Do not claim that creating multiple wallet addresses provides sufficient anonymity.



Do not implement custom cryptographic primitives.



Public transaction visibility, network metadata, timing, amounts, and wallet funding patterns must be included in the threat model.



The initial development blockchain may use transparent transactions, but it must not be presented as an anonymous production payment system.



\## 22. Distributed Feed and Indexing



Use hybrid feeds with distributed indexing.



Support:



\- Latest.

\- Trending.

\- Topics.

\- Local.

\- For You.



Requirements:



\- No authoritative global feed server.

\- Multiple independent indexing providers.

\- Lightweight metadata indexing.

\- Fetch full content on demand.

\- Merge results from multiple providers.

\- Verify content signatures and hashes.

\- Perform personalized ranking locally.

\- Keep user interest profiles on the user's device.

\- Support indexing provider compensation.

\- Prevent or mitigate spam and popularity manipulation.



Do not assume that distributed search guarantees complete results.



\## 23. Hybrid Decentralized Moderation



Use four moderation layers.



\### Protocol Validation



\- Signature validation.

\- File size limits.

\- Format validation.

\- Payment validation.

\- Replay protection.

\- Technical anti-spam rules.



\### Node Policy



\- Operators control which content they store, index, and distribute.

\- Operators can reject content according to their policies and applicable legal obligations.



\### Community Moderation



\- Independent moderation lists.

\- Signed content labels.

\- Community reporting.

\- Versioned moderation policies.

\- Topic-specific moderation.



\### Client Moderation



\- User-selected moderation lists.

\- Keyword filters.

\- Sensitive media filters.

\- Spam and scam protection.

\- Personal information protection.

\- Local content blocking.



Requirements:



\- No single moderator controls the entire network.

\- Support signed tombstones for publisher-requested removal.

\- Do not claim that tombstones delete all existing copies.

\- Support lawful content rejection.

\- Provide mechanisms for terminating incompatible storage contracts.

\- Investigate proportional refunds and dispute resolution.

\- Prevent moderation reports from automatically becoming an economic attack mechanism.



Decentralization does not remove legal responsibilities.



\## 24. Security Requirements



Maintain an explicit threat model covering:



\- Blockchain consensus attacks.

\- Double spending.

\- Unauthorized issuance.

\- Malicious validators.

\- Sybil attacks.

\- Eclipse attacks.

\- Malicious bootstrap nodes.

\- Malicious resource providers.

\- Verifier collusion.

\- Fake resource proofs.

\- Traffic correlation.

\- Identity correlation.

\- Wallet compromise.

\- Key leakage.

\- Malicious media.

\- Denial of service.

\- Replay attacks.

\- Spam.

\- Supply chain attacks.

\- Malicious software updates.

\- Resource exhaustion.

\- Economic manipulation.



Use secure defaults.



Do not expose private keys through logs, telemetry, crash reports, or debugging output.



Do not enable mandatory telemetry.



Do not expose unsafe RPC methods publicly.



Development keys and test accounts must never be reused in production.



Require security review before enabling features that control real cryptocurrency or promise anonymity.



\## 25. Documentation and Agent Instructions



Create and maintain AGENTS.md as the primary repository instruction file.



AGENTS.md should define:



\- Project objectives.

\- Approved architectural decisions.

\- Development conventions.

\- Rust coding conventions.

\- TypeScript coding conventions.

\- UI consistency.

\- Testing requirements.

\- Security requirements.

\- Documentation requirements.

\- Phase boundaries.

\- Rules for future coding agents.

\- Restrictions against silently changing approved decisions.



Maintain documentation incrementally.



Suggested documentation:



```text

docs/

├── PROJECT\_STATUS.md

├── ROADMAP.md

├── ARCHITECTURE.md

├── GLOSSARY.md

├── LIMITATIONS.md

├── development/

│   ├── WINDOWS\_SETUP.md

│   └── BUILD\_AND\_RUN.md

├── learning/

│   ├── 01-blockchain-fundamentals.md

│   ├── 02-polkadot-sdk.md

│   ├── 03-runtime-and-pallets.md

│   └── 04-consensus-and-finality.md

├── security/

│   ├── THREAT\_MODEL.md

│   └── SECURITY\_REQUIREMENTS.md

├── economics/

│   └── ECONOMIC\_MODEL.md

└── decisions/

&#x20;   └── ADR-0001-native-solochain.md

```



Record architectural decisions using ADRs.



Distinguish approved decisions from proposals.



After each development milestone, update PROJECT\_STATUS.md with:



\- Completed work.

\- Tests performed.

\- Actual results.

\- Known limitations.

\- Unresolved problems.

\- Architectural decisions.

\- Next recommended task.



Do not create excessive documentation or duplicate information unnecessarily.



\## 26. Development Roadmap



\### Phase 0 — Environment and Architecture Validation



\- Inspect the current repository.

\- Inspect the Windows development environment.

\- Detect installed dependencies.

\- Review official Polkadot SDK documentation.

\- Verify the current Solochain Template.

\- Select and pin a compatible SDK revision.

\- Verify native Windows compatibility.

\- Estimate compilation resource requirements.

\- Identify dependency and licensing constraints.

\- Establish AGENTS.md and initial documentation.

\- Produce an implementation plan.



\### Phase 1 — Blockchain Foundation



\- Initialize the official Solochain Template.

\- Compile the blockchain natively on Windows.

\- Run a local development chain.

\- Observe block production.

\- Observe block finalization.

\- Inspect genesis configuration.

\- Inspect runtime metadata.

\- Use development accounts.

\- Transfer native cryptocurrency.

\- Inspect transaction fees.

\- Understand account balances.

\- Understand block and state hashes.

\- Run at least two connected local nodes.

\- Verify blockchain synchronization.



\### Phase 2 — Custom Blockchain Fundamentals



\- Understand FRAME.

\- Understand runtime configuration.

\- Understand pallets.

\- Understand extrinsics.

\- Understand storage.

\- Understand events.

\- Understand errors.

\- Understand transaction weights.

\- Implement a small educational custom pallet.

\- Write unit tests and integration tests.

\- Introduce configurable cryptocurrency parameters.

\- Evaluate validator selection and staking.



\### Phase 3 — Resource Network Foundation



\- Implement the Rust resource node.

\- Establish peer discovery.

\- Implement content-addressed storage.

\- Implement peer-to-peer content transfer.

\- Implement replication.

\- Implement resource limits.

\- Test peer disconnection and recovery.



\### Phase 4 — Resource Economy



\- Implement resource node registration.

\- Investigate public IP verification.

\- Implement hybrid resource staking.

\- Implement storage contracts.

\- Implement escrow.

\- Prototype resource proofs.

\- Implement verified reward settlement.

\- Model cryptocurrency issuance.

\- Prototype micropayment channels.



\### Phase 5 — Social Application



\- Build the static React application with Vite.

\- Implement thread-scoped identities.

\- Implement posts and comments.

\- Implement reactions.

\- Implement local activity history.

\- Implement media compression.

\- Implement media retention.

\- Implement distributed indexing.

\- Implement hybrid feed.

\- Implement decentralized moderation.



\### Phase 6 — Anonymous Communication and Private Payments



\- Evaluate reviewed anonymous routing protocols.

\- Prototype community relay circuits.

\- Implement privacy-preserving social communication.

\- Evaluate private payment mechanisms.

\- Test wallet and social identity separation.

\- Perform privacy threat analysis.



\### Phase 7 — Desktop Resource Node



\- Build the Tauri desktop application.

\- Implement node configuration.

\- Implement storage and bandwidth limits.

\- Display verified contribution statistics.

\- Display reward and contract information.

\- Implement safe start and stop operations.

\- Support Windows, Linux, and macOS packaging.



\### Phase 8 — Distributed Testnet



\- Run independent blockchain validators.

\- Run community resource nodes.

\- Test synchronization and network partitions.

\- Test resource proof attacks.

\- Test economic abuse.

\- Test node churn.

\- Test storage availability.

\- Test anonymous routing limitations.

\- Benchmark resource consumption.

\- Perform security testing.



\### Phase 9 — Mainnet Readiness



\- Independent security audits.

\- Economic model review.

\- Privacy protocol review.

\- Validator decentralization review.

\- Genesis configuration review.

\- Software update security.

\- Incident response planning.

\- Legal and operational review.

\- Explicit approval before launching any real-value cryptocurrency.



\## 27. Educational Workflow



Before implementing an important feature, explain in Indonesian:



1\. What the feature is.

2\. Why the feature is required.

3\. How it works internally.

4\. How Polkadot SDK or the selected framework supports it.

5\. Which files will be modified.

6\. Important security implications.

7\. How the implementation will be tested.

8\. What I should understand after completing the task.



After implementation:



\- Explain the important source code.

\- Show the actual commands used.

\- Show actual test results.

\- Explain errors encountered.

\- Explain how to reproduce the result manually.

\- Provide a small learning exercise where appropriate.



Do not fabricate command output or test results.



\## 28. Current Task — Start With Phase 0 Only



Do not implement the social media application yet.



Do not implement custom consensus, Proof of Resource, staking, anonymous routing, private payments, or production cryptocurrency yet.



Your first task is to:



1\. Inspect the current project directory.

2\. Determine whether this is an empty repository or an existing project.

3\. Inspect the native Windows development environment.

4\. Detect Rust, Cargo, Rustup, Git, MSVC, LLVM, Clang, CMake, and Protobuf where required.

5\. Review the official Solochain Template and its actual dependency requirements.

6\. Identify the exact supported Rust toolchain.

7\. Identify the selected SDK revision and licensing requirements.

8\. Check available disk space and memory.

9\. Identify potential native Windows compatibility issues.

10\. Propose the minimal initial repository structure.

11\. Create initial AGENTS.md and essential project documentation without unnecessary scaffolding.

12\. Explain the Solochain architecture in Indonesian.

13\. Present the exact plan for Phase 1.



Do not install system dependencies without approval.



Do not start a large compilation without explaining the estimated resource requirements and obtaining approval.



Do not use mainnet funds or create a real-value cryptocurrency.



Stop after Phase 0 and wait for my approval before proceeding to Phase 1.



The immediate objective is not to build the entire product.



The immediate objective is to establish a reliable native Windows blockchain development environment and help me understand the foundation of our own independent blockchain.

