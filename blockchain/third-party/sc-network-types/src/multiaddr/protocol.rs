// This file is part of Substrate.

// Copyright (C) Parity Technologies (UK) Ltd.
// SPDX-License-Identifier: GPL-3.0-or-later WITH Classpath-exception-2.0

// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.

// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU General Public License for more details.

// You should have received a copy of the GNU General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

use crate::multihash::Multihash;
use litep2p::types::multiaddr::Protocol as LiteP2pProtocol;
use multiaddr::Protocol as LibP2pProtocol;
use std::{
	borrow::Cow,
	fmt::{self, Debug, Display},
	net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

// Log target for this file.
const LOG_TARGET: &str = "sub-libp2p";

/// [`Protocol`] describes all possible multiaddress protocols.
#[derive(PartialEq, Eq, Clone, Debug)]
pub enum Protocol<'a> {
	Dccp(u16),
	Dns(Cow<'a, str>),
	Dns4(Cow<'a, str>),
	Dns6(Cow<'a, str>),
	Dnsaddr(Cow<'a, str>),
	Http,
	Https,
	Ip4(Ipv4Addr),
	Ip6(Ipv6Addr),
	P2pWebRtcDirect,
	P2pWebRtcStar,
	WebRTCDirect,
	Certhash(Multihash),
	P2pWebSocketStar,
	/// Contains the "port" to contact. Similar to TCP or UDP, 0 means "assign me a port".
	Memory(u64),
	Onion(Cow<'a, [u8; 10]>, u16),
	Onion3(Cow<'a, [u8; 35]>, u16),
	P2p(Multihash),
	P2pCircuit,
	Quic,
	QuicV1,
	Sctp(u16),
	Tcp(u16),
	Tls,
	Noise,
	Udp(u16),
	Udt,
	Unix(Cow<'a, str>),
	Utp,
	Ws(Cow<'a, str>),
	Wss(Cow<'a, str>),
}

impl Display for Protocol<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let protocol = LiteP2pProtocol::from(self.clone());
		Display::fmt(&protocol, f)
	}
}

impl From<IpAddr> for Protocol<'_> {
	#[inline]
	fn from(addr: IpAddr) -> Self {
		match addr {
			IpAddr::V4(addr) => Protocol::Ip4(addr),
			IpAddr::V6(addr) => Protocol::Ip6(addr),
		}
	}
}

impl From<Ipv4Addr> for Protocol<'_> {
	#[inline]
	fn from(addr: Ipv4Addr) -> Self {
		Protocol::Ip4(addr)
	}
}

impl From<Ipv6Addr> for Protocol<'_> {
	#[inline]
	fn from(addr: Ipv6Addr) -> Self {
		Protocol::Ip6(addr)
	}
}

macro_rules! impl_protocol_conversion {
	($external:ident, $peer:ty) => {
		impl<'a> From<$external<'a>> for Protocol<'a> {
			fn from(protocol: $external<'a>) -> Self {
				match protocol {
					$external::Dccp(port) => Protocol::Dccp(port),
					$external::Dns(str) => Protocol::Dns(str),
					$external::Dns4(str) => Protocol::Dns4(str),
					$external::Dns6(str) => Protocol::Dns6(str),
					$external::Dnsaddr(str) => Protocol::Dnsaddr(str),
					$external::Http => Protocol::Http,
					$external::Https => Protocol::Https,
					$external::Ip4(ipv4_addr) => Protocol::Ip4(ipv4_addr),
					$external::Ip6(ipv6_addr) => Protocol::Ip6(ipv6_addr),
					$external::P2pWebRtcDirect => Protocol::P2pWebRtcDirect,
					$external::P2pWebRtcStar => Protocol::P2pWebRtcStar,
					$external::Certhash(multihash) => Protocol::Certhash(multihash.into()),
					$external::P2pWebSocketStar => Protocol::P2pWebSocketStar,
					$external::Memory(port) => Protocol::Memory(port),
					$external::Onion(str, port) => Protocol::Onion(str, port),
					$external::Onion3(addr) => Protocol::Onion3(Cow::Owned(*addr.hash()), addr.port()),
					$external::P2p(peer_id) => Protocol::P2p((*peer_id.as_ref()).into()),
					$external::P2pCircuit => Protocol::P2pCircuit,
					$external::Quic => Protocol::Quic,
					$external::QuicV1 => Protocol::QuicV1,
					$external::Sctp(port) => Protocol::Sctp(port),
					$external::Tcp(port) => Protocol::Tcp(port),
					$external::Tls => Protocol::Tls,
					$external::Noise => Protocol::Noise,
					$external::Udp(port) => Protocol::Udp(port),
					$external::Udt => Protocol::Udt,
					$external::Unix(str) => Protocol::Unix(str),
					$external::Utp => Protocol::Utp,
					$external::Ws(str) => Protocol::Ws(str),
					$external::Wss(str) => Protocol::Wss(str),
					$external::WebRTCDirect => Protocol::WebRTCDirect,
					protocol => {
						log::error!(
							target: LOG_TARGET,
							"Got unsupported multiaddr protocol '{}'",
							protocol.tag(),
						);
						// Strictly speaking, this conversion is incorrect. But making protocol conversion
						// fallible would significantly complicate the client code. As DCCP transport is not
						// used by substrate, this conversion should be safe.
						Protocol::Dccp(0)
					},
				}
			}
		}

		impl<'a> From<Protocol<'a>> for $external<'a> {
			fn from(protocol: Protocol<'a>) -> Self {
				match protocol {
					Protocol::Dccp(port) => $external::Dccp(port),
					Protocol::Dns(str) => $external::Dns(str),
					Protocol::Dns4(str) => $external::Dns4(str),
					Protocol::Dns6(str) => $external::Dns6(str),
					Protocol::Dnsaddr(str) => $external::Dnsaddr(str),
					Protocol::Http => $external::Http,
					Protocol::Https => $external::Https,
					Protocol::Ip4(ipv4_addr) => $external::Ip4(ipv4_addr),
					Protocol::Ip6(ipv6_addr) => $external::Ip6(ipv6_addr),
					Protocol::P2pWebRtcDirect => $external::P2pWebRtcDirect,
					Protocol::P2pWebRtcStar => $external::P2pWebRtcStar,
					// Protocol #280 is called `WebRTC` in multiaddr-17.0 and `WebRTCDirect` in
					// multiaddr-18.1.
					Protocol::WebRTCDirect => $external::WebRTCDirect,
					Protocol::Certhash(multihash) => $external::Certhash(multihash.into()),
					Protocol::P2pWebSocketStar => $external::P2pWebSocketStar,
					Protocol::Memory(port) => $external::Memory(port),
					Protocol::Onion(str, port) => $external::Onion(str, port),
					Protocol::Onion3(str, port) => $external::Onion3((str.into_owned(), port).into()),
					Protocol::P2p(multihash) => {
						$external::P2p(<$peer>::from_bytes(&multihash.to_bytes()).unwrap_or_else(|_| {
							// This is better than making conversion fallible and complicating the
							// client code.
							log::error!(
								target: LOG_TARGET,
								"Received multiaddr with p2p multihash which is not a valid \
								 peer_id. Replacing with random peer_id."
							);
							<$peer>::random()
						}).into())
					},
					Protocol::P2pCircuit => $external::P2pCircuit,
					Protocol::Quic => $external::Quic,
					Protocol::QuicV1 => $external::QuicV1,
					Protocol::Sctp(port) => $external::Sctp(port),
					Protocol::Tcp(port) => $external::Tcp(port),
					Protocol::Tls => $external::Tls,
					Protocol::Noise => $external::Noise,
					Protocol::Udp(port) => $external::Udp(port),
					Protocol::Udt => $external::Udt,
					Protocol::Unix(str) => $external::Unix(str),
					Protocol::Utp => $external::Utp,
					Protocol::Ws(str) => $external::Ws(str),
					Protocol::Wss(str) => $external::Wss(str),
				}
			}
		}
	};
}

impl_protocol_conversion!(LiteP2pProtocol, litep2p::PeerId);
impl_protocol_conversion!(LibP2pProtocol, libp2p_identity::PeerId);
