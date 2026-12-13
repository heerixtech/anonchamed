# Anonchamed changes to libp2p-websocket 0.44.0

This copy is from the published `libp2p-websocket` 0.44.0 crate at
rust-libp2p commit `4725f46f0d0e14f3ef4e88edc085729c1312dff6`, under
`transports/websocket`. The original MIT notices remain in its source files.

On 2026-12-13, Anonchamed updated the default trust store to use the upstream
`webpki-roots` 1.0.10 or later bundle in response to RUSTSEC-2026-0381. The
store consumes the upstream Rustls trust anchors directly. Explicit trust
anchors supplied by callers continue to use the original Rustls builder.
Local tests cover the updated root list and a WSS connection with a disposable
loopback certificate. Keep the tests when updating the rust-libp2p dependency.
