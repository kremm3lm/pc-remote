//! Local-only ("block internet") guard shared by the Telegram relay tunnel,
//! the in-app updater and the agent window.
//!
//! When Local-only mode is on the agent opens no outbound internet
//! connections at all: the relay loop waits (and drops any live WebSocket)
//! and update checks/downloads refuse to run. The LAN HTTP/WebSocket server
//! keeps serving the phone app on the same Wi-Fi exactly as before.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::sync::watch;

/// Error text returned by any blocked network operation.
pub const BLOCKED_ERROR: &str = "blocked by Local-only mode (internet is off)";

pub struct NetMode {
    local_only: AtomicBool,
    tx: watch::Sender<bool>,
}

impl NetMode {
    pub fn new(local_only: bool) -> Arc<Self> {
        let (tx, _rx) = watch::channel(local_only);
        Arc::new(Self {
            local_only: AtomicBool::new(local_only),
            tx,
        })
    }

    /// True while all outbound internet traffic is blocked.
    pub fn local_only(&self) -> bool {
        self.local_only.load(Ordering::SeqCst)
    }

    /// Switches Local-only mode at runtime. The relay loop watches
    /// [`NetMode::subscribe`], wakes immediately and closes any live socket
    /// when the mode is switched on.
    pub fn set_local_only(&self, on: bool) {
        self.local_only.store(on, Ordering::SeqCst);
        let _ = self.tx.send_replace(on);
    }

    /// Change feed for the relay tunnel and update workers.
    pub fn subscribe(&self) -> watch::Receiver<bool> {
        self.tx.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_and_updates_local_only_mode() {
        let net = NetMode::new(false);
        assert!(!net.local_only());
        let mut rx = net.subscribe();
        assert!(!*rx.borrow_and_update());
        net.set_local_only(true);
        assert!(net.local_only());
        assert!(*rx.borrow_and_update());
        assert!(rx.has_changed().unwrap_or(false) == false);
        net.set_local_only(false);
        assert!(!net.local_only());
        assert!(!*rx.borrow_and_update());
    }

    #[test]
    fn starts_blocked_when_configured() {
        let net = NetMode::new(true);
        assert!(net.local_only());
        assert!(*net.subscribe().borrow());
        net.set_local_only(false);
        assert!(!net.local_only());
    }
}
