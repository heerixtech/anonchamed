# Anonchamed changes to sc-service 0.64.0

This directory contains the published SDK crate from Polkadot SDK revision
`0ef46015315b7fb3579422d3ce0f20951dc36d7d` at `substrate/client/service`.
It retains its upstream license and copyright notices.

Anonchamed replaced the task manager's shutdown dependency with a shared
Futures oneshot receiver on 2026-12-13. Dropping the sender wakes the active
task wrappers and late clones. The task wrappers still select shutdown before
the task if both are ready. The change removes the `exit-future` dependency.

When updating the SDK, review the upstream task manager and repeat the native
shutdown, essential-task failure, database restart, and mixed finality tests.
