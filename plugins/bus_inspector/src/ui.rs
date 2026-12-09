//! Building the panel's declarative [`UiNode`] tree from the plugin state.

use crate::state::{Msg, State};
use kroner_plugin_api::{ButtonVariant, RichRow, TextStyle, Tone, UiNode};

pub const PANEL_ID: &str = "bus_inspector_panel";
pub const PANEL_TITLE: &str = "Message Bus";

pub const W_TOPIC_INPUT: &str = "topic_input";
pub const W_PAYLOAD_INPUT: &str = "payload_input";
pub const W_PUBLISH: &str = "publish";
pub const W_EMPTY_JSON: &str = "empty_json";
pub const W_CLEAR_PAYLOAD: &str = "clear_payload";
pub const W_FILTER_TEXT: &str = "filter_text";
pub const W_TOPIC_FILTER: &str = "topic_filter";
pub const W_SHOW_SERVICE: &str = "show_service";
pub const W_CLEAR_LOGS: &str = "clear_logs";
pub const W_USE: &str = "use";
pub const W_RESEND: &str = "resend";

/// Internal service topics, hidden unless "Service traffic" is on.
const SERVICE_TOPICS: &[&str] = &[
    "log.line",
    "host.status",
    "process.snapshot",
    "process.kill",
    "plugin.registry",
    "plugin.load",
    "plugin.unload",
    "plugin.refresh",
    "bus.snapshot",
];

fn is_service_topic(topic: &str) -> bool {
    SERVICE_TOPICS.contains(&topic)
}

/// The messages currently visible with the active filters applied.
fn visible(s: &State) -> Vec<&Msg> {
    let needle = s.filter_text.to_lowercase();
    s.msgs
        .iter()
        .filter(|m| s.show_service || !is_service_topic(&m.topic))
        .filter(|m| s.filter_topic.as_deref().is_none_or(|t| m.topic == t))
        .filter(|m| {
            needle.is_empty()
                || m.sender.to_lowercase().contains(&needle)
                || m.topic.to_lowercase().contains(&needle)
                || m.payload.to_lowercase().contains(&needle)
        })
        .collect()
}

/// Renders the whole panel (under the state lock).
pub fn render() {
    crate::state::with(|s| {
        let root = tree(s);
        kroner_plugin_api::support::render(PANEL_ID, PANEL_TITLE, &root);
    });
}

fn tree(s: &State) -> UiNode {
    // Publish form ----------------------------------------------------------
    let trimmed = s.payload_input.trim();
    let payload_badge: Option<(String, Tone)> = if trimmed.is_empty() {
        None
    } else if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
        Some(("JSON".to_string(), Tone::Success))
    } else if trimmed.starts_with('{') || trimmed.starts_with('[') {
        Some(("Invalid JSON".to_string(), Tone::Warning))
    } else {
        Some(("Text".to_string(), Tone::Neutral))
    };

    let mut publish_card = vec![
        UiNode::styled("Topic", TextStyle::Small),
        UiNode::text_input(W_TOPIC_INPUT, s.topic_input.clone(), "e.g. demo.topic"),
    ];
    if let Some((text, tone)) = payload_badge {
        publish_card.push(UiNode::Badge { text, tone });
    }
    publish_card.push(UiNode::text_input(
        W_PAYLOAD_INPUT,
        s.payload_input.clone(),
        "{\"key\": \"value\"}",
    ));
    publish_card.push(UiNode::row(vec![
        UiNode::button(W_PUBLISH, "Publish", ButtonVariant::Primary),
        UiNode::button(W_EMPTY_JSON, "{}", ButtonVariant::Secondary),
        UiNode::button(W_CLEAR_PAYLOAD, "Clear", ButtonVariant::Ghost),
    ]));

    // Message log filters ---------------------------------------------------
    let rows = visible(s);
    let mut topic_options = vec!["All topics".to_string()];
    for (topic, _) in &s.topics {
        if rows.iter().any(|m| &m.topic == topic) && !topic_options.contains(topic) {
            topic_options.push(topic.clone());
        }
    }
    let selected = s
        .filter_topic
        .clone()
        .unwrap_or_else(|| "All topics".to_string());

    let title = if rows.len() == s.msgs.len() {
        format!("Recent messages ({})", s.msgs.len())
    } else {
        format!("Recent messages ({}/{})", rows.len(), s.msgs.len())
    };

    let table_rows = rows
        .iter()
        .map(|m| {
            let key = serde_json::to_string(&(m.topic.clone(), m.payload.clone()))
                .unwrap_or_default();
            RichRow {
                cells: vec![m.sender.clone(), m.topic.clone(), m.payload.clone()],
                actions: vec![
                    RichRow::action(W_USE, "Use", ButtonVariant::Ghost),
                    RichRow::action(W_RESEND, "Resend", ButtonVariant::Secondary),
                ],
                key: key.into(),
            }
        })
        .collect();

    let empty_hint = if s.msgs.is_empty() {
        "No messages yet."
    } else if rows.is_empty() {
        "No messages match the current filter."
    } else {
        ""
    };

    let children = vec![
        UiNode::heading(PANEL_TITLE),
        UiNode::muted("Publish messages and inspect traffic between plugins"),
        UiNode::card("Publish", publish_card),
        UiNode::row(vec![
            UiNode::text_input(W_FILTER_TEXT, s.filter_text.clone(), "Filter..."),
            UiNode::Select {
                id: W_TOPIC_FILTER.to_string(),
                options: topic_options,
                selected: Some(selected),
            },
            UiNode::Checkbox {
                id: W_SHOW_SERVICE.to_string(),
                label: "Service traffic".to_string(),
                checked: s.show_service,
            },
            UiNode::button(W_CLEAR_LOGS, "Clear", ButtonVariant::Ghost),
        ]),
        UiNode::card(
            title.as_str(),
            if empty_hint.is_empty() {
                vec![UiNode::RichTable {
                    columns: vec!["SENDER".to_string(), "TOPIC".to_string(), "PAYLOAD".to_string()],
                    rows: table_rows,
                }]
            } else {
                vec![UiNode::styled(empty_hint, TextStyle::Muted)]
            },
        ),
    ];
    UiNode::column(children)
}
