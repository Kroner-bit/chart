//! Building the panel's declarative [`UiNode`] tree from the plugin state.

use crate::state::State;
use kroner_plugin_api::{RichRow, TextStyle, UiNode};

pub const PANEL_ID: &str = "bus_graph_panel";
pub const PANEL_TITLE: &str = "Bus Graph";

/// Renders the whole panel (under the state lock).
pub fn render() {
    crate::state::with(|s| {
        let root = tree(s);
        kroner_plugin_api::support::render(PANEL_ID, PANEL_TITLE, &root);
    });
}

fn tree(s: &State) -> UiNode {
    let senders: usize = s.edges.iter().map(|e| e.sender.clone()).collect::<std::collections::BTreeSet<_>>().len();
    let topics: usize = s
        .edges
        .iter()
        .map(|e| e.topic.clone())
        .chain(s.subscriptions.iter().map(|(_, t)| t.clone()))
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let subscribers: usize = s.subscriptions.iter().map(|(o, _)| o.clone()).collect::<std::collections::BTreeSet<_>>().len();

    let stats = format!(
        "{} publishers  \u{b7}  {} topics  \u{b7}  {} subscribers  \u{b7}  {:.1} msg/s  \u{b7}  {}/s",
        senders,
        topics,
        subscribers,
        s.total_msgs_per_sec(),
        kroner_ui_fmt_bytes(s.total_bytes_per_sec()),
    );

    let mut rows: Vec<&kroner_plugin_api::BusEdge> = s.edges.iter().collect();
    rows.sort_by(|a, b| b.bytes_per_sec.total_cmp(&a.bytes_per_sec));
    let table_rows = rows
        .iter()
        .map(|e| {
            RichRow {
                cells: vec![
                    e.sender.clone(),
                    e.topic.clone(),
                    format!("{:.1}", e.msgs_per_sec),
                    format!("{}/s", kroner_ui_fmt_bytes(e.bytes_per_sec)),
                    e.messages.to_string(),
                    kroner_ui_fmt_bytes(e.bytes as f64),
                ],
                actions: Vec::new(),
                key: format!("{}|{}", e.sender, e.topic).into(),
            }
        })
        .collect();

    let children = vec![
        UiNode::heading(PANEL_TITLE),
        UiNode::styled(stats, TextStyle::Small),
        UiNode::bus_graph(s.edges.clone(), s.subscriptions.clone()),
        UiNode::card(
            "Traffic per topic",
            if rows.is_empty() {
                vec![UiNode::styled("No messages published yet.", TextStyle::Muted)]
            } else {
                vec![UiNode::RichTable {
                    columns: vec![
                        "SENDER".to_string(),
                        "TOPIC".to_string(),
                        "MSG/S".to_string(),
                        "RATE".to_string(),
                        "TOTAL MSG".to_string(),
                        "TOTAL DATA".to_string(),
                    ],
                    rows: table_rows,
                }]
            },
        ),
    ];
    UiNode::column(children)
}

/// Byte-count formatting for the stats line and the traffic table.
fn kroner_ui_fmt_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        format!("{bytes:.0} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{:.2} MB", bytes / (1024.0 * 1024.0))
    }
}
