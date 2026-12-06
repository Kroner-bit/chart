use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct BusEvent {
    pub sender: String,
    pub topic: String,
    pub payload: Vec<u8>,
}

/// Time constant of the rate estimate, in seconds. A steady stream of N
/// messages per second converges to a rate of N.
const RATE_TAU: f64 = 2.0;

#[derive(Clone)]
struct PySubscriber {
    owner: String,
    tx: Sender<BusEvent>,
}

/// Traffic of one (sender, topic) pair.
#[derive(Clone)]
struct Edge {
    messages: u64,
    bytes: u64,
    msg_rate: f64,
    byte_rate: f64,
    last: Instant,
}

impl Edge {
    fn new(now: Instant) -> Self {
        Self {
            messages: 0,
            bytes: 0,
            msg_rate: 0.0,
            byte_rate: 0.0,
            last: now,
        }
    }

    /// Lets the rate decay to `now`. Called before reading or updating.
    fn decay(&mut self, now: Instant) {
        let dt = now.duration_since(self.last).as_secs_f64();
        let k = (-dt / RATE_TAU).exp();
        self.msg_rate *= k;
        self.byte_rate *= k;
        self.last = now;
    }
}

/// One traffic edge as shown in the Bus Graph.
#[derive(Debug, Clone)]
pub struct EdgeView {
    pub sender: String,
    pub topic: String,
    pub messages: u64,
    pub bytes: u64,
    pub msgs_per_sec: f64,
    pub bytes_per_sec: f64,
}

/// Point-in-time view of the bus for the UI.
#[derive(Debug, Clone, Default)]
pub struct BusSnapshot {
    pub edges: Vec<EdgeView>,
    /// (subscriber, topic) pairs.
    pub subscriptions: Vec<(String, String)>,
}

/// Central publish/subscribe bus. Subscribers are channels: each plugin
/// process has a writer thread that forwards its events to the process.
#[derive(Clone)]
pub struct MessageBus {
    subs: Arc<Mutex<HashMap<String, Vec<PySubscriber>>>>,
    edges: Arc<Mutex<HashMap<(String, String), Edge>>>,
    ui_log_tx: Sender<BusEvent>,
    pub ui_log_rx: Receiver<BusEvent>,
}

impl MessageBus {
    pub fn new() -> Self {
        let (ui_log_tx, ui_log_rx) = unbounded();
        Self {
            subs: Arc::new(Mutex::new(HashMap::new())),
            edges: Arc::new(Mutex::new(HashMap::new())),
            ui_log_tx,
            ui_log_rx,
        }
    }

    pub fn subscribe(&self, owner: String, topic: String, tx: Sender<BusEvent>) {
        tracing::info!(owner = %owner, topic = %topic, "Bus: subscriber added");
        let mut subs = self.subs.lock().unwrap();
        subs.entry(topic).or_default().push(PySubscriber { owner, tx });
    }

    /// Drops every subscription of `owner` and its traffic history (plugin unload or exit).
    pub fn unsubscribe_owner(&self, owner: &str) {
        let mut removed = 0usize;
        {
            let mut subs = self.subs.lock().unwrap();
            subs.retain(|_, list| {
                let before = list.len();
                list.retain(|s| s.owner != owner);
                removed += before - list.len();
                !list.is_empty()
            });
        }
        self.edges.lock().unwrap().retain(|(sender, _), _| sender != owner);
        if removed > 0 {
            tracing::info!(owner = %owner, removed = removed, "Bus: subscribers removed");
        }
    }

    pub fn publish(&self, sender: String, topic: String, payload: Vec<u8>) {
        tracing::debug!(sender = %sender, topic = %topic, payload_len = payload.len(), "Bus: publish");
        let now = Instant::now();
        let len = payload.len() as u64;
        {
            let mut edges = self.edges.lock().unwrap();
            let edge = edges
                .entry((sender.clone(), topic.clone()))
                .or_insert_with(|| Edge::new(now));
            edge.decay(now);
            edge.messages += 1;
            edge.bytes += len;
            edge.msg_rate += 1.0 / RATE_TAU;
            edge.byte_rate += len as f64 / RATE_TAU;
        }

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

    /// Current traffic and subscriptions, with rates decayed to now.
    pub fn snapshot(&self) -> BusSnapshot {
        let now = Instant::now();
        let edges = {
            let mut map = self.edges.lock().unwrap();
            map.iter_mut()
                .map(|((sender, topic), edge)| {
                    edge.decay(now);
                    EdgeView {
                        sender: sender.clone(),
                        topic: topic.clone(),
                        messages: edge.messages,
                        bytes: edge.bytes,
                        msgs_per_sec: edge.msg_rate,
                        bytes_per_sec: edge.byte_rate,
                    }
                })
                .collect()
        };
        let subscriptions = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .flat_map(|(topic, list)| list.iter().map(move |s| (s.owner.clone(), topic.clone())))
            .collect();
        BusSnapshot {
            edges,
            subscriptions,
        }
    }
}
