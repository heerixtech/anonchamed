# Anonchamed changes to Multibase 0.9.3

This copy comes from the published `multibase` 0.9.3 crate at upstream revision
`cdeda567ce45c8d37ced0fd4eac7f7bac5a445c3`. The upstream MIT license is in
`LICENSE`.

Anonchamed removes the Base45 and Base256Emoji implementations, their format
prefixes, their decoding error conversions, and their dependencies. All other
codec implementations are carried over from upstream. The manifest uses a
standalone workspace and omits the unpublished targets from this copy.

Dependency upgrades should check the upstream changes, reapply the removals,
and verify all three Cargo lockfiles and the supported format fixtures.
