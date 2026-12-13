// SPDX-License-Identifier: GPL-3.0-or-later WITH Classpath-exception-2.0

use futures::{channel::oneshot, future::Shared, FutureExt};

pub(super) type Shutdown = Shared<oneshot::Receiver<()>>;
pub(super) type ShutdownSender = oneshot::Sender<()>;

pub(super) fn shutdown_signal() -> (ShutdownSender, Shutdown) {
	let (sender, receiver) = oneshot::channel();
	(sender, receiver.shared())
}
