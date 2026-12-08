use anyhow::{ensure, Context, Result};
use clap::{Args, Parser, Subcommand};
use libp2p::{identity, multiaddr::Protocol, Multiaddr};
use resource_node::store::{read_bounded, write_new_file, ContentId, Store};
use resource_node::{
    browser,
    network::{self, NetworkConfig},
    onion,
};
use std::{collections::HashSet, net::SocketAddr, path::PathBuf, time::Duration};

#[derive(Parser)]
#[command(about = "Anonchamed development resource node")]
struct Cli {
    /// Directory for the local identity and content store.
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Maximum aggregate bytes of stored content.
    #[arg(long, default_value_t = 32 * 1024 * 1024, value_parser = clap::value_parser!(u64).range(1..))]
    storage_bytes: u64,

    /// Maximum bytes in one content object.
    #[arg(long, default_value_t = 1024 * 1024, value_parser = clap::value_parser!(u32).range(1..=1024 * 1024))]
    max_object_bytes: u32,

    /// Maximum number of stored content objects.
    #[arg(long, default_value_t = 256, value_parser = clap::value_parser!(u32).range(1..=256))]
    max_objects: u32,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Bridge the browser social API to one Tor v3 onion service over loopback SOCKS.
    OnionGateway {
        #[arg(long)]
        http_listen: SocketAddr,
        #[arg(long)]
        socks: SocketAddr,
        #[arg(long)]
        onion: String,
        #[arg(long, default_value = "http://127.0.0.1:5173")]
        web_origin: String,
    },
    /// Import a local file while the store is offline and print its SHA-256 content ID.
    Add { file: PathBuf },
    /// Advertise and serve local content, optionally pulling selected replicas.
    Serve {
        #[command(flatten)]
        network: NetworkArgs,
        /// Content ID to replicate. Repeat for up to 32 objects.
        #[arg(long)]
        replicate: Vec<ContentId>,
        /// Opt in to the loopback browser gateway.
        #[arg(long)]
        http_listen: Option<SocketAddr>,
        /// Exact browser origin allowed to publish to this gateway.
        #[arg(long, default_value = "http://127.0.0.1:5173")]
        web_origin: String,
        /// Exclude signed events with this text from the browser index and resource serving.
        #[arg(long, requires = "http_listen")]
        deny_word: Vec<String>,
    },
    /// Retrieve an object to a new output file and keep a verified local copy.
    Fetch {
        #[command(flatten)]
        network: NetworkArgs,
        /// Stop waiting for providers and responses after this many seconds.
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=600))]
        timeout_seconds: u64,
        id: ContentId,
        output: PathBuf,
    },
    /// Sign the chain-specific registration message with this store's Ed25519 identity.
    RegistrationProof {
        genesis: ContentId,
        account: ContentId,
        nonce: u64,
        expires: u32,
    },
    /// Fetch directly from a registered peer and report the verified retrieval.
    VerifyRetrieval {
        peer: Multiaddr,
        node_key: ContentId,
        challenge: ContentId,
        id: ContentId,
        bytes: u32,
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u64).range(1..=600))]
        timeout_seconds: u64,
    },
}

#[derive(Args)]
struct NetworkArgs {
    /// IP/TCP address for this node.
    #[arg(long, default_value = "/ip4/127.0.0.1/tcp/0")]
    listen: Multiaddr,
    /// Reachable peer address ending in /p2p/<peer-id>. Repeat for up to 16 peers.
    #[arg(long)]
    bootstrap: Vec<Multiaddr>,
}

impl NetworkArgs {
    fn into_config(self) -> Result<NetworkConfig> {
        ensure!(
            self.bootstrap.len() <= 16,
            "at most 16 bootstrap addresses are supported"
        );
        Ok(NetworkConfig {
            listen: self.listen,
            bootstrap: self.bootstrap,
            direct: false,
            browser: None,
            request_timeout: Duration::from_secs(5),
        })
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Command::OnionGateway {
        http_listen,
        socks,
        onion,
        web_origin,
    } = &cli.command
    {
        return onion::serve(*http_listen, *socks, onion, web_origin).await;
    }
    let data_dir = cli
        .data_dir
        .context("--data-dir is required for resource storage commands")?;
    let mut store = Store::open(
        &data_dir,
        cli.storage_bytes,
        cli.max_objects as usize,
        cli.max_object_bytes as usize,
    )
    .with_context(|| format!("cannot open storage directory {}", data_dir.display()))?;
    match cli.command {
        Command::OnionGateway { .. } => unreachable!("gateway does not open a resource store"),
        Command::Add { file } => {
            let bytes = read_bounded(&file, store.max_object_bytes)?;
            let id = ContentId::of(&bytes);
            store.put(id, &bytes)?;
            println!("{id}");
        }
        Command::Serve {
            network,
            mut replicate,
            http_listen,
            web_origin,
            deny_word,
        } => {
            ensure!(
                replicate.len() <= 32,
                "at most 32 replication targets are supported"
            );
            let mut unique = HashSet::new();
            replicate.retain(|id| unique.insert(*id));
            let mut network = network.into_config()?;
            network.browser = http_listen.map(|listen| browser::BrowserConfig {
                listen,
                origin: web_origin,
                denied_words: deny_word,
            });
            network::run(&mut store, network, replicate, false).await?;
        }
        Command::Fetch {
            network,
            timeout_seconds,
            id,
            output,
        } => {
            ensure!(!output.try_exists()?, "output file already exists");
            if !store.contains(id) {
                tokio::time::timeout(
                    Duration::from_secs(timeout_seconds),
                    network::run(&mut store, network.into_config()?, vec![id], true),
                )
                .await
                .with_context(|| format!("timed out fetching {id}"))??;
            }
            let bytes = store
                .get(id)?
                .context("fetch stopped before the object was available")?;
            write_new_file(&output, &bytes)?;
            println!("{id}");
        }
        Command::RegistrationProof {
            genesis,
            account,
            nonce,
            expires,
        } => {
            let key = store.identity()?.try_into_ed25519()?;
            let node_key = key.public().to_bytes();
            let mut message = b"anonchamed/resource-registration/v1".to_vec();
            message.extend(genesis.0);
            message.extend(account.0);
            message.extend(node_key);
            message.extend(nonce.to_le_bytes());
            message.extend(expires.to_le_bytes());
            println!(
                "{} {}",
                hex::encode(node_key),
                hex::encode(key.sign(&message))
            );
        }
        Command::VerifyRetrieval {
            peer,
            node_key,
            challenge,
            id,
            bytes,
            timeout_seconds,
        } => {
            ensure!(
                bytes > 0 && bytes as usize <= store.max_object_bytes,
                "invalid expected object size"
            );
            let public = identity::ed25519::PublicKey::try_from_bytes(&node_key.0)?;
            let expected_peer = identity::PublicKey::from(public).to_peer_id();
            ensure!(
                peer.iter().last() == Some(Protocol::P2p(expected_peer)),
                "peer ID does not match the registered node key"
            );
            let config = NetworkConfig {
                listen: "/ip4/127.0.0.1/tcp/0".parse()?,
                bootstrap: vec![peer],
                direct: true,
                browser: None,
                request_timeout: Duration::from_secs(timeout_seconds),
            };
            tokio::time::timeout(
                Duration::from_secs(timeout_seconds),
                network::run(&mut store, config, vec![id], true),
            )
            .await
            .with_context(|| format!("timed out verifying {id}"))??;
            let actual = store.get(id)?.context("verified object is missing")?.len();
            ensure!(
                actual == bytes as usize,
                "retrieved object size does not match the contract"
            );
            println!("ATTEST {challenge} {id} {actual} {expected_peer}");
        }
    }
    Ok(())
}
