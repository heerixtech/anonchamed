use crate::{
    bandwidth::{Bandwidth, Stream},
    browser,
    managed::Snapshot,
    protocol::{ContentCodec, PROTOCOL},
    store::{ContentId, Store},
};
use anyhow::{ensure, Context, Result};
use libp2p::{
    connection_limits::{self, ConnectionLimits},
    core::upgrade,
    futures::StreamExt,
    identify,
    kad::{
        self,
        store::{MemoryStore, MemoryStoreConfig},
    },
    multiaddr::Protocol,
    noise, request_response,
    swarm::{
        dial_opts::{DialOpts, PeerCondition},
        NetworkBehaviour, SwarmEvent,
    },
    tcp, yamux, Multiaddr, PeerId, StreamProtocol, Swarm, Transport,
};
use std::{
    collections::{HashSet, VecDeque},
    future::Future,
    io,
    time::Duration,
};
use tokio::sync::watch;

const DISCOVERY: StreamProtocol = StreamProtocol::new("/anonchamed/kad/1");
const MAX_CONNECTIONS: u32 = 16;
const MAX_STREAMS_PER_CONNECTION: usize = 4;
const MAX_PROVIDERS_PER_ROUND: usize = 16;
const MAX_PENDING_ANNOUNCEMENTS: usize = 4;

#[derive(NetworkBehaviour)]
struct Behaviour {
    limits: connection_limits::Behaviour,
    identify: identify::Behaviour,
    kad: kad::Behaviour<MemoryStore>,
    content: request_response::Behaviour<ContentCodec>,
}

pub struct NetworkConfig {
    pub listen: Multiaddr,
    pub bootstrap: Vec<Multiaddr>,
    pub direct: bool,
    pub browser: Option<browser::BrowserConfig>,
    pub request_timeout: Duration,
}

struct Pull {
    content: ContentId,
    query: Option<kad::QueryId>,
    providers: VecDeque<PeerId>,
    seen: HashSet<PeerId>,
    request: Option<request_response::OutboundRequestId>,
}

struct Network<'a> {
    swarm: Swarm<Behaviour>,
    store: &'a mut Store,
    bootstrap: Vec<(PeerId, Multiaddr)>,
    queue: VecDeque<ContentId>,
    announce: VecDeque<ContentId>,
    announcements: HashSet<kad::QueryId>,
    unavailable: HashSet<ContentId>,
    pull: Option<Pull>,
    fetch_once: bool,
    direct_peer: Option<PeerId>,
    index: Option<browser::Index>,
}

pub async fn run(
    store: &mut Store,
    config: NetworkConfig,
    requested: Vec<ContentId>,
    fetch_once: bool,
) -> Result<()> {
    run_inner(
        store,
        config,
        requested,
        fetch_once,
        None,
        tokio::signal::ctrl_c(),
    )
    .await
}

pub(crate) struct Monitor {
    pub limits: Bandwidth,
    pub updates: watch::Sender<Snapshot>,
}

pub(crate) async fn run_inner(
    store: &mut Store,
    config: NetworkConfig,
    requested: Vec<ContentId>,
    fetch_once: bool,
    monitor: Option<Monitor>,
    stop: impl Future<Output = io::Result<()>>,
) -> Result<()> {
    ensure!(
        is_tcp_address(&config.listen),
        "listen address must use IP/TCP"
    );
    let bootstrap = config
        .bootstrap
        .into_iter()
        .map(bootstrap_peer)
        .collect::<Result<Vec<_>>>()?;
    let key = store.identity()?;
    let local = key.public().to_peer_id();
    let direct_peer = if config.direct {
        let [(peer, _)] = bootstrap.as_slice() else {
            anyhow::bail!("direct retrieval needs exactly one peer");
        };
        ensure!(*peer != local, "direct retrieval requires a remote peer");
        Some(*peer)
    } else {
        None
    };
    let limits = ConnectionLimits::default()
        .with_max_established(Some(MAX_CONNECTIONS))
        .with_max_established_per_peer(Some(1))
        .with_max_pending_incoming(Some(8))
        .with_max_pending_outgoing(Some(8));
    let mut kad_config = kad::Config::new(DISCOVERY);
    kad_config.set_query_timeout(Duration::from_secs(5));
    let records = MemoryStore::with_config(
        local,
        MemoryStoreConfig {
            max_records: 0,
            ..Default::default()
        },
    );
    let mut kad = kad::Behaviour::with_config(local, records, kad_config);
    kad.set_mode(Some(kad::Mode::Server));
    let behaviour = Behaviour {
        limits: connection_limits::Behaviour::new(limits),
        identify: identify::Behaviour::new(identify::Config::new(
            "/anonchamed/resource/1".into(),
            key.public(),
        )),
        kad,
        content: request_response::Behaviour::with_codec(
            ContentCodec(store.max_object_bytes),
            [(PROTOCOL, request_response::ProtocolSupport::Full)],
            request_response::Config::default()
                .with_request_timeout(config.request_timeout)
                .with_max_concurrent_streams(MAX_STREAMS_PER_CONNECTION),
        ),
    };
    let bandwidth = monitor.as_ref().map(|monitor| monitor.limits.clone());
    let transport = tcp::tokio::Transport::new(tcp::Config::default().nodelay(true))
        .map(move |stream, _| Stream::new(stream, bandwidth.clone()))
        .upgrade(upgrade::Version::V1Lazy)
        .authenticate(noise::Config::new(&key)?)
        .multiplex(yamux::Config::default())
        .timeout(Duration::from_secs(10))
        .boxed();
    let mut swarm = Swarm::new(
        transport,
        behaviour,
        local,
        libp2p::swarm::Config::with_tokio_executor()
            .with_idle_connection_timeout(Duration::from_secs(60)),
    );
    swarm.listen_on(config.listen)?;
    let index = config
        .browser
        .as_ref()
        .map(|config| browser::Index::load(config, store));
    let announce = store
        .ids()
        .filter(|id| !index.as_ref().is_some_and(|index| index.denied(*id)))
        .collect();
    let mut gateway = match config.browser {
        Some(ref config) => Some(browser::listen(config).await?),
        None => None,
    };
    let mut network = Network {
        swarm,
        store,
        bootstrap,
        queue: requested.into(),
        announce,
        announcements: HashSet::new(),
        unavailable: HashSet::new(),
        pull: None,
        fetch_once,
        direct_peer,
        index,
    };
    for (peer, address) in &network.bootstrap {
        if *peer != local {
            network
                .swarm
                .behaviour_mut()
                .kad
                .add_address(peer, address.clone());
        }
    }
    let mut interval = tokio::time::interval(Duration::from_secs(2));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut refresh = tokio::time::interval(Duration::from_secs(20));
    refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    tokio::pin!(stop);
    let mut listen_address = None;
    loop {
        if fetch_once && network.queue.is_empty() && network.pull.is_none() {
            return Ok(());
        }
        tokio::select! {
            event = network.swarm.select_next_some() => {
                match event {
                    SwarmEvent::NewListenAddr { address, .. } => {
                        eprintln!("LISTEN {address}/p2p/{local}");
                        listen_address = Some(format!("{address}/p2p/{local}"));
                        if matches!(address.iter().next(), Some(Protocol::Ip4(ip)) if !ip.is_unspecified())
                            || matches!(address.iter().next(), Some(Protocol::Ip6(ip)) if !ip.is_unspecified())
                        {
                            network.swarm.add_external_address(address);
                        }
                        network.publish_stats(monitor.as_ref(), listen_address.as_deref());
                    }
                    SwarmEvent::ListenerClosed { reason, .. } => {
                        reason.context("listener failed")?;
                        anyhow::bail!("listener closed");
                    }
                    SwarmEvent::Behaviour(event) => network.on_event(event)?,
                    _ => {}
                }
            }
            _ = interval.tick() => {
                if listen_address.is_some() {
                    network.tick();
                }
                network.publish_stats(monitor.as_ref(), listen_address.as_deref());
            }
            _ = refresh.tick() => {
                if network.announce.is_empty() {
                    network.announce.extend(
                        network.store.ids().filter(|id| {
                            !network.unavailable.contains(id)
                                && !network.index.as_ref().is_some_and(|index| index.denied(*id))
                        }),
                    );
                }
            }
            request = async {
                match gateway.as_mut() {
                    Some(gateway) => gateway.requests.recv().await,
                    None => std::future::pending().await,
                }
            } => {
                let Some(request) = request else { anyhow::bail!("browser gateway stopped") };
                if let Some(index) = &mut network.index {
                    if let Some(content) = index.handle(network.store, request) {
                        network.announce.push_back(content);
                    }
                }
            }
            result = &mut stop => {
                result?;
                ensure!(!fetch_once, "retrieval was interrupted");
                network.publish_stats(monitor.as_ref(), None);
                return Ok(());
            }
        }
    }
}

impl Network<'_> {
    fn publish_stats(&self, monitor: Option<&Monitor>, listen: Option<&str>) {
        let Some(monitor) = monitor else { return };
        let (verified_objects, verified_bytes) = self.store.usage();
        let (downloaded_bytes, uploaded_bytes) = monitor.limits.totals();
        monitor.updates.send_modify(|status| {
            status.listen = listen.map(str::to_owned);
            status.peers = self.swarm.connected_peers().count();
            status.verified_objects = verified_objects;
            status.verified_bytes = verified_bytes;
            status.downloaded_bytes = downloaded_bytes;
            status.uploaded_bytes = uploaded_bytes;
        });
    }

    fn tick(&mut self) {
        let local = *self.swarm.local_peer_id();
        for (peer, address) in &self.bootstrap {
            if *peer != local && !self.swarm.is_connected(peer) {
                let opts = DialOpts::peer_id(*peer)
                    .condition(PeerCondition::DisconnectedAndNotDialing)
                    .addresses(vec![address.clone()])
                    .build();
                let _ = self.swarm.dial(opts);
            }
        }
        while self.announcements.len() < MAX_PENDING_ANNOUNCEMENTS {
            let Some(content) = self.announce.pop_front() else {
                break;
            };
            match self
                .swarm
                .behaviour_mut()
                .kad
                .start_providing(record_key(content))
            {
                Ok(query) => {
                    self.announcements.insert(query);
                }
                Err(error) => eprintln!("cannot announce {content}: {error}"),
            }
        }
        if self.pull.is_none() {
            while let Some(content) = self.queue.pop_front() {
                if self.direct_peer.is_some() || !self.store.contains(content) {
                    let (query, providers) = match self.direct_peer {
                        Some(peer) => (None, VecDeque::from([peer])),
                        None => (
                            Some(
                                self.swarm
                                    .behaviour_mut()
                                    .kad
                                    .get_providers(record_key(content)),
                            ),
                            VecDeque::new(),
                        ),
                    };
                    self.pull = Some(Pull {
                        content,
                        query,
                        providers,
                        seen: HashSet::new(),
                        request: None,
                    });
                    self.advance_pull();
                    break;
                }
            }
        }
    }

    fn on_event(&mut self, event: BehaviourEvent) -> Result<()> {
        match event {
            BehaviourEvent::Identify(identify::Event::Received { peer_id, info, .. })
                if info.protocols.contains(&DISCOVERY) =>
            {
                for address in info.listen_addrs.into_iter().filter(is_tcp_address).take(8) {
                    self.swarm
                        .behaviour_mut()
                        .kad
                        .add_address(&peer_id, address);
                }
            }
            BehaviourEvent::Kad(kad::Event::OutboundQueryProgressed {
                id, result, step, ..
            }) => {
                if step.last {
                    self.announcements.remove(&id);
                }
                if let Some(pull) = self.pull.as_mut().filter(|pull| pull.query == Some(id)) {
                    if let kad::QueryResult::GetProviders(Ok(
                        kad::GetProvidersOk::FoundProviders { providers, .. },
                    )) = result
                    {
                        for peer in providers {
                            if pull.seen.len() == MAX_PROVIDERS_PER_ROUND {
                                break;
                            }
                            if peer != *self.swarm.local_peer_id() && pull.seen.insert(peer) {
                                pull.providers.push_back(peer);
                            }
                        }
                    }
                    if step.last {
                        pull.query = None;
                    }
                    self.advance_pull();
                }
            }
            BehaviourEvent::Content(request_response::Event::Message { message, .. }) => {
                self.on_message(message)?;
            }
            BehaviourEvent::Content(request_response::Event::OutboundFailure {
                request_id,
                ..
            }) => {
                if let Some(pull) = self
                    .pull
                    .as_mut()
                    .filter(|pull| pull.request == Some(request_id))
                {
                    pull.request = None;
                    self.advance_pull();
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn on_message(
        &mut self,
        message: request_response::Message<ContentId, Option<Vec<u8>>>,
    ) -> Result<()> {
        match message {
            request_response::Message::Request {
                request, channel, ..
            } => {
                let response = match self.unavailable.contains(&request)
                    || self
                        .index
                        .as_ref()
                        .is_some_and(|index| index.denied(request))
                {
                    true => Ok(None),
                    false => self.store.get(request),
                };
                let response = match response {
                    Ok(value) => value,
                    Err(error) => {
                        eprintln!("cannot serve {request}: {error}");
                        self.unavailable.insert(request);
                        self.announce.retain(|id| *id != request);
                        self.swarm
                            .behaviour_mut()
                            .kad
                            .stop_providing(&record_key(request));
                        None
                    }
                };
                let _ = self
                    .swarm
                    .behaviour_mut()
                    .content
                    .send_response(channel, response);
            }
            request_response::Message::Response {
                request_id,
                response,
            } => {
                let Some(pull) = self
                    .pull
                    .as_mut()
                    .filter(|pull| pull.request == Some(request_id))
                else {
                    return Ok(());
                };
                pull.request = None;
                let content = pull.content;
                let Some(bytes) = response.filter(|bytes| ContentId::of(bytes) == content) else {
                    self.advance_pull();
                    return Ok(());
                };
                if let Some(query) = pull.query {
                    if let Some(mut query) = self.swarm.behaviour_mut().kad.query_mut(&query) {
                        query.finish();
                    }
                }
                self.pull = None;
                if self
                    .index
                    .as_ref()
                    .is_some_and(|index| index.rejected_by_policy(&bytes))
                {
                    eprintln!("cannot replicate {content}: rejected by node policy");
                    return Ok(());
                }
                match self.store.put(content, &bytes) {
                    Ok(()) => {
                        if let Some(index) = &mut self.index {
                            index.observe(content, &bytes);
                        }
                        self.announce.push_back(content);
                        eprintln!("STORED {content}");
                    }
                    Err(error) if self.fetch_once => return Err(error.into()),
                    Err(error) => eprintln!("cannot replicate {content}: {error}"),
                }
            }
        }
        Ok(())
    }

    fn advance_pull(&mut self) {
        let Some(pull) = self.pull.as_mut() else {
            return;
        };
        if pull.request.is_some() {
            return;
        }
        if let Some(peer) = pull.providers.pop_front() {
            pull.request = Some(
                self.swarm
                    .behaviour_mut()
                    .content
                    .send_request(&peer, pull.content),
            );
        } else if pull.query.is_none() {
            self.queue.push_back(pull.content);
            self.pull = None;
        }
    }
}

fn record_key(content: ContentId) -> kad::RecordKey {
    kad::RecordKey::new(&content.0)
}

pub(crate) fn is_tcp_address(address: &Multiaddr) -> bool {
    let mut parts = address.iter();
    matches!(parts.next(), Some(Protocol::Ip4(_) | Protocol::Ip6(_)))
        && matches!(parts.next(), Some(Protocol::Tcp(_)))
        && parts.next().is_none()
}

pub(crate) fn bootstrap_peer(mut address: Multiaddr) -> Result<(PeerId, Multiaddr)> {
    let Some(Protocol::P2p(peer)) = address.pop() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "bootstrap address needs a /p2p/<peer-id> suffix",
        )
        .into());
    };
    ensure!(
        is_tcp_address(&address),
        "bootstrap must use an IP/TCP address"
    );
    Ok((peer, address))
}
