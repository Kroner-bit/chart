use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct BusEvent {
    pub sender: String,
    pub topic: String,
    pub payload: Vec<u8>,
}

#[derive(Clone)]
struct PySubscriber {
    owner: String,
    tx: Sender<BusEvent>,
}

/// Central publish/subscribe bus. Subscribers are channels: each plugin
/// process has a writer thread that forwards its events to the process.
#[derive(Clone)]
pub struct MessageBus {
    subs: Arc<Mutex<HashMap<String, Vec<PySubscriber>>>>,
    ui_log_tx: Sender<BusEvent>,
    pub ui_log_rx: Receiver<BusEvent>,
}

impl MessageBus {
    pub fn new() -> Self {
        let (ui_log_tx, ui_log_rx) = unbounded();
        Self {
            subs: Arc::new(Mutex::new(HashMap::new())),
            ui_log_tx,
            ui_log_rx,
        }
    }

    pub fn subscribe(&self, owner: String, topic: String, tx: Sender<BusEvent>) {
        tracing::info!(owner = %owner, topic = %topic, "Bus: subscriber added");
        let mut subs = self.subs.lock().unwrap();
        subs.entry(topic).or_default().push(PySubscriber { owner, tx });
    }

    /// Drops every subscription of `owner` (plugin unload or exit).
    pub fn unsubscribe_owner(&self, owner: &str) {
        let mut subs = self.subs.lock().unwrap();
        let mut removed = 0usize;
        subs.retain(|_, list| {
            let before = list.len();
            list.retain(|s| s.owner != owner);
            removed += before - list.len();
            !list.is_empty()
        });
        if removed > 0 {
            tracing::info!(owner = %owner, removed = removed, "Bus: subscribers removed");
        }
    }

    pub fn publish(&self, sender: String, topic: String, payload: Vec<u8>) {
        tracing::debug!(sender = %sender, topic = %topic, payload_len = payload.len(), "Bus: publish");
        let event = BusEvent {
            sender,
            topic: topic.clone(),
            payload,
        };
        let _ = self.ui_log_tx.send(event.clone());

        let targets = self.subs.lock().unwrap().get(&topic).cloned().unwrap_or_default();
        for sub in targets {
            let _ = sub.tx.send(event.clone());
        }
    }
}
