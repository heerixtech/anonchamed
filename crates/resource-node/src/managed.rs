use crate::{
    bandwidth::Bandwidth,
    network::{self, Monitor, NetworkConfig},
    store::{ContentId, Store},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{
    sync::{oneshot, watch},
    task::{spawn, spawn_blocking, JoinHandle},
};

const MAX_OBJECT: usize = 1024 * 1024;
const MAX_OBJECTS: usize = 256;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub listen: String,
    pub bootstrap: Vec<String>,
    pub replicas: Vec<String>,
    pub storage_mib: u32,
    pub download_kib: u32,
    pub upload_kib: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            listen: "/ip4/127.0.0.1/tcp/0".to_owned(),
            bootstrap: Vec::new(),
            replicas: Vec::new(),
            storage_mib: 32,
            download_kib: 1024,
            upload_kib: 512,
        }
    }
}

impl Settings {
    fn network(&self) -> Result<(NetworkConfig, Vec<ContentId>)> {
        ensure!(
            (1..=256).contains(&self.storage_mib),
            "Storage limit must be 1–256 MiB."
        );
        ensure!(
            (16..=65_536).contains(&self.upload_kib) && (16..=65_536).contains(&self.download_kib),
            "Upload and download limits must be 16–65,536 KiB/s."
        );
        let listen = self
            .listen
            .trim()
            .parse()
            .context("Enter a valid listen multiaddress.")?;
        ensure!(
            network::is_tcp_address(&listen),
            "Listen address must use IP/TCP."
        );
        ensure!(
            self.bootstrap.len() <= 16,
            "Set at most 16 bootstrap peers."
        );
        let bootstrap = self
            .bootstrap
            .iter()
            .map(|value| {
                let address: libp2p::Multiaddr = value
                    .trim()
                    .parse()
                    .context("Enter a valid bootstrap multiaddress.")?;
                network::bootstrap_peer(address.clone())?;
                Ok(address)
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(self.replicas.len() <= 32, "Set at most 32 replica IDs.");
        let mut known = HashSet::new();
        let replicas = self
            .replicas
            .iter()
            .map(|value| {
                value
                    .trim()
                    .parse()
                    .context("Replica IDs must be SHA-256 digests.")
            })
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .filter(|id| known.insert(*id))
            .collect();
        Ok((
            NetworkConfig {
                listen,
                bootstrap,
                direct: false,
                browser: None,
                request_timeout: Duration::from_secs(
                    10 + 2 * 1024_u64.div_ceil(u64::from(self.upload_kib.min(self.download_kib))),
                ),
            },
            replicas,
        ))
    }

    pub fn validate(&self) -> Result<()> {
        self.network().map(|_| ())
    }

    fn open(&self, root: &Path) -> Result<Store> {
        Store::open(
            root,
            u64::from(self.storage_mib) * MAX_OBJECT as u64,
            MAX_OBJECTS,
            MAX_OBJECT,
        )
        .context("Cannot open resource storage")
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub listen: Option<String>,
    pub peer_id: String,
    pub node_key: String,
    pub peers: usize,
    pub verified_objects: usize,
    pub verified_bytes: u64,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
}

impl Snapshot {
    fn read(store: &Store) -> Result<Self> {
        let key = store.identity()?.try_into_ed25519()?;
        let (verified_objects, verified_bytes) = store.usage();
        let peer_id = libp2p::identity::PublicKey::from(key.public()).to_peer_id();
        Ok(Self {
            listen: None,
            peer_id: peer_id.to_string(),
            node_key: hex::encode(key.public().to_bytes()),
            peers: 0,
            verified_objects,
            verified_bytes,
            downloaded_bytes: 0,
            uploaded_bytes: 0,
        })
    }
}

pub async fn inspect(root: PathBuf, settings: Settings) -> Result<Snapshot> {
    spawn_blocking(move || Snapshot::read(&settings.open(&root)?)).await?
}

pub async fn import(
    root: PathBuf,
    settings: Settings,
    bytes: Vec<u8>,
) -> Result<(String, Snapshot)> {
    ensure!(
        bytes.len() <= MAX_OBJECT && !bytes.is_empty(),
        "Choose a nonempty file of at most 1 MiB."
    );
    spawn_blocking(move || {
        let mut store = settings.open(&root)?;
        let id = ContentId::of(&bytes);
        store.put(id, &bytes)?;
        Ok((id.to_string(), Snapshot::read(&store)?))
    })
    .await?
}

pub struct Session {
    stop: oneshot::Sender<()>,
    updates: watch::Receiver<Snapshot>,
    task: JoinHandle<Result<()>>,
}

impl Session {
    pub async fn start(root: PathBuf, settings: Settings) -> Result<Self> {
        let (network, replicas) = settings.network()?;
        let limits = Bandwidth::new(settings.download_kib, settings.upload_kib);
        let (mut store, initial) = spawn_blocking(move || {
            let store = settings.open(&root)?;
            let initial = Snapshot::read(&store)?;
            Ok::<_, anyhow::Error>((store, initial))
        })
        .await??;
        let (updates, receiver) = watch::channel(initial);
        let (stop, signal) = oneshot::channel();
        let task = spawn(async move {
            network::run_inner(
                &mut store,
                network,
                replicas,
                false,
                Some(Monitor { limits, updates }),
                async {
                    let _ = signal.await;
                    Ok(())
                },
            )
            .await
        });
        Ok(Self {
            stop,
            updates: receiver,
            task,
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        self.updates.borrow().clone()
    }

    pub fn finished(&self) -> bool {
        self.task.is_finished()
    }

    pub async fn stop(self) -> Result<Snapshot> {
        let _ = self.stop.send(());
        self.task.await??;
        let mut snapshot = self.updates.borrow().clone();
        snapshot.listen = None;
        snapshot.peers = 0;
        Ok(snapshot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn verifies_import_holds_store_during_service_and_restarts_with_same_identity() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().to_owned();
        let settings = Settings::default();
        let (id, before) = import(path.clone(), settings.clone(), b"verified fixture".to_vec())
            .await
            .unwrap();
        assert_eq!(id, ContentId::of(b"verified fixture").to_string());
        assert_eq!(before.verified_bytes, 16);
        let mut session = Session::start(path.clone(), settings.clone())
            .await
            .unwrap();
        tokio::time::timeout(
            Duration::from_secs(5),
            session.updates.wait_for(|status| status.listen.is_some()),
        )
        .await
        .unwrap()
        .unwrap();
        assert!(Session::start(path.clone(), settings.clone())
            .await
            .is_err());
        let stopped = session.stop().await.unwrap();
        assert!(stopped.listen.is_none());
        let restarted = Session::start(path.clone(), settings.clone())
            .await
            .unwrap()
            .stop()
            .await
            .unwrap();
        assert_eq!(restarted.node_key, before.node_key);
        assert_eq!(restarted.verified_objects, 1);
        assert!(import(path, settings, vec![0; MAX_OBJECT + 1])
            .await
            .is_err());
    }
}
