use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct BusEvent {
    pub sender: String,
    pub topic: String,
    pub payload: Vec<u8>,
}

/// Sender id used for messages emitted by the host UI itself.
pub const HOST_SENDER: &str = "HostUI";

/// Special topic: subscribing to `"*"` delivers every published message,
/// regardless of topic (used by the Message Bus inspector plugin).
pub const WILDCARD_TOPIC: &str = "*";

/// Idle timeout after which `HostUI` edges are removed from the Bus Graph.
/// Plugin edges stay until the plugin is unloaded.
pub const HOST_EDGE_IDLE_TTL: Duration = Duration::from_secs(60);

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
    last_sent: Instant,
}

impl Edge {
    fn new(now: Instant) -> Self {
        Self {
            messages: 0,
            bytes: 0,
            msg_rate: 0.0,
            byte_rate: 0.0,
            last: now,
            last_sent: now,
        }
    }

    /// Lets the rate decay to `now`. Called before reading or updating.
    fn decay(&mut self, now: Instant) {
        let dt = now.saturating_duration_since(self.last).as_secs_f64();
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

    /// True while at least one subscriber listens to `topic` (or to the
    /// `"*"` wildcard). Used to skip publishing snapshots nobody reads.
    pub fn has_subscribers(&self, topic: &str) -> bool {
        let subs = self.subs.lock().unwrap();
        let exact = subs.get(topic).map_or(false, |l| !l.is_empty());
        let wildcard = subs.get(WILDCARD_TOPIC).map_or(false, |l| !l.is_empty());
        exact || wildcard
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
        self.publish_at(sender, topic, payload, Instant::now());
    }

    fn publish_at(&self, sender: String, topic: String, payload: Vec<u8>, now: Instant) {
        tracing::debug!(sender = %sender, topic = %topic, payload_len = payload.len(), "Bus: publish");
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
            edge.last_sent = now;
        }

        let event = BusEvent {
            sender,
            topic: topic.clone(),
            payload,
        };
        let _ = self.ui_log_tx.send(event.clone());

        // Exact-topic subscribers first, then the wildcard subscribers.
        let targets: Vec<PySubscriber> = {
            let subs = self.subs.lock().unwrap();
            let mut t = subs.get(&topic).cloned().unwrap_or_default();
            t.extend(subs.get(WILDCARD_TOPIC).cloned().unwrap_or_default());
            t
        };
        for sub in targets {
            let _ = sub.tx.send(event.clone());
        }
    }

    /// Returns every known topic (subscribed or recently active) with its
    /// current subscriber count, sorted alphabetically. The wildcard topic
    /// itself is not a real topic and is not listed.
    pub fn known_topics(&self) -> Vec<(String, usize)> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        {
            let subs = self.subs.lock().unwrap();
            for (topic, list) in subs.iter() {
                if topic == WILDCARD_TOPIC {
                    continue;
                }
                if !list.is_empty() {
                    counts.insert(topic.clone(), list.len());
                }
            }
        }
        {
            let edges = self.edges.lock().unwrap();
            for (_, topic) in edges.keys() {
                counts.entry(topic.clone()).or_insert(0);
            }
        }
        let mut list: Vec<(String, usize)> = counts.into_iter().collect();
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list
    }

    /// Current traffic and subscriptions, with rates decayed to now.
    /// Idle `HostUI` edges older than [`HOST_EDGE_IDLE_TTL`] are pruned.
    pub fn snapshot(&self) -> BusSnapshot {
        self.snapshot_at(Instant::now())
    }

    fn snapshot_at(&self, now: Instant) -> BusSnapshot {
        let edges = {
            let mut map = self.edges.lock().unwrap();
            map.retain(|(sender, _), edge| {
                sender != HOST_SENDER
                    || now.saturating_duration_since(edge.last_sent) < HOST_EDGE_IDLE_TTL
            });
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
            .filter(|(topic, _)| topic.as_str() != WILDCARD_TOPIC)
            .flat_map(|(topic, list)| list.iter().map(move |s| (s.owner.clone(), topic.clone())))
            .collect();
        BusSnapshot {
            edges,
            subscriptions,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_edges_expire_after_idle_ttl_while_plugin_edges_stay() {
        let bus = MessageBus::new();
        let t0 = Instant::now();

        bus.publish_at(HOST_SENDER.to_string(), "browser.open".to_string(), b"{}".to_vec(), t0);
        bus.publish_at("py_plugin".to_string(), "demo.topic".to_string(), b"{}".to_vec(), t0);

        // Before 60s, both edges are present.
        let snap_before = bus.snapshot_at(t0 + Duration::from_secs(59));
        assert_eq!(snap_before.edges.len(), 2);

        // At 60s, HostUI edge is removed, plugin edge remains.
        let snap_after = bus.snapshot_at(t0 + Duration::from_secs(60));
        assert_eq!(snap_after.edges.len(), 1);
        assert_eq!(snap_after.edges[0].sender, "py_plugin");
    }

    #[test]
    fn host_edge_timer_resets_on_new_publish() {
        let bus = MessageBus::new();
        let t0 = Instant::now();

        bus.publish_at(HOST_SENDER.to_string(), "browser.open".to_string(), b"{}".to_vec(), t0);
        // Publish again at +40s; snapshot at +80s (only 40s since last send) must keep it.
        bus.publish_at(
            HOST_SENDER.to_string(),
            "browser.open".to_string(),
            b"{}".to_vec(),
            t0 + Duration::from_secs(40),
        );
        let snap_mid = bus.snapshot_at(t0 + Duration::from_secs(80));
        assert_eq!(snap_mid.edges.len(), 1);

        // At +100s (60s after second publish), it expires.
        let snap_end = bus.snapshot_at(t0 + Duration::from_secs(100));
        assert!(snap_end.edges.is_empty());
    }

    #[test]
    fn wildcard_subscription_receives_every_topic() {
        let bus = MessageBus::new();
        let (tx, rx) = unbounded();
        bus.subscribe("inspector".to_string(), WILDCARD_TOPIC.to_string(), tx);

        bus.publish("a".to_string(), "demo.topic".to_string(), b"{}".to_vec());
        bus.publish("b".to_string(), "other.topic".to_string(), b"{}".to_vec());

        assert_eq!(rx.len(), 2);
        assert_eq!(rx.recv().unwrap().topic, "demo.topic");
        assert_eq!(rx.recv().unwrap().topic, "other.topic");

        // Unsubscribing the owner removes the wildcard subscription too.
        bus.unsubscribe_owner("inspector");
        bus.publish("a".to_string(), "demo.topic".to_string(), b"{}".to_vec());
        assert!(rx.is_empty());

        // The wildcard itself is not reported as a known topic.
        let (tx2, _rx2) = unbounded();
        bus.subscribe("inspector".to_string(), WILDCARD_TOPIC.to_string(), tx2);
        assert!(bus.known_topics().iter().all(|(t, _)| t != WILDCARD_TOPIC));
        assert!(bus.snapshot().subscriptions.iter().all(|(o, t)| !(o == "inspector" && t == WILDCARD_TOPIC)));
    }

    #[test]
    fn known_topics_combines_subscriptions_and_edges() {
        let bus = MessageBus::new();
        let (tx, _rx) = unbounded();
        bus.subscribe("rust_plugin".to_string(), "browser.open".to_string(), tx);
        bus.publish("py_plugin".to_string(), "demo.topic".to_string(), b"{}".to_vec());

        assert_eq!(
            bus.known_topics(),
            vec![
                ("browser.open".to_string(), 1),
                ("demo.topic".to_string(), 0),
            ]
        );
    }
}
