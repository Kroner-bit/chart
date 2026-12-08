//! Building the panel's declarative [`UiNode`] tree from the plugin state.

use crate::state::State;
use kroner_plugin_api::{ButtonVariant, LogLine, TextStyle, Tone, UiNode};

pub const PANEL_ID: &str = "log_viewer_panel";
pub const PANEL_TITLE: &str = "Logs";

pub const W_FILTER: &str = "filter";
pub const W_SHOW_DEBUG: &str = "show_debug";
pub const W_OPEN_FILE: &str = "open_file";
pub const W_EXPORT: &str = "export";
pub const W_CLEAR: &str = "clear";

/// Maps a raw log line to a display tone based on its level marker.
fn classify(line: &str) -> Tone {
    if line.contains(" ERROR ") {
        Tone::Danger
    } else if line.contains(" WARN ") {
        Tone::Warning
    } else if line.contains(" DEBUG ") {
        Tone::Accent
    } else {
        Tone::Neutral
    }
}

/// Renders the whole panel. Runs under the state lock; the tree is built
/// from owned copies of what it needs.
pub fn render() {
    crate::state::with(|s| {
        let root = tree(s);
        kroner_plugin_api::support::render(PANEL_ID, PANEL_TITLE, &root);
    });
}

/// The lines currently visible with the active filter applied.
fn visible(s: &State) -> Vec<String> {
    let needle = s.filter.to_lowercase();
    s.lines
        .iter()
        .filter(|l| s.show_debug || !(l.contains(" DEBUG ") || l.contains(" TRACE ")))
        .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
        .cloned()
        .collect()
}

fn tree(s: &State) -> UiNode {
    let lines = visible(s);
    let total = s.lines.len();
    let shown = lines.len();
    let status = s.status.clone();

    let mut controls = vec![
        UiNode::text_input(W_FILTER, s.filter.clone(), "Filter..."),
        UiNode::Checkbox {
            id: W_SHOW_DEBUG.to_string(),
            label: "Debug / trace".to_string(),
            checked: s.show_debug,
        },
        UiNode::button(W_EXPORT, "Export", ButtonVariant::Secondary),
        UiNode::button(W_OPEN_FILE, "Open file", ButtonVariant::Secondary),
        UiNode::button(W_CLEAR, "Clear view", ButtonVariant::Ghost),
    ];
    controls.shrink_to_fit();

    let mut children = vec![
        UiNode::heading(PANEL_TITLE),
        UiNode::muted("Live log feed from the host kernel (topic: log.line)"),
        UiNode::row(controls),
    ];
    if !status.is_empty() {
        children.push(UiNode::styled(status, TextStyle::Small));
    }
    children.push(UiNode::styled(
        format!("Showing {shown} of {total} lines"),
        TextStyle::Small,
    ));
    children.push(UiNode::log_view(
        lines.into_iter().map(|l| { let tone = classify(&l); LogLine::new(l, tone) }).collect(),
    ));
    UiNode::column(children)
}
