//! Building the panel's declarative [`UiNode`] tree from the plugin state.

use crate::state::{State, RELOAD_BADGE};
use kroner_plugin_api::{ButtonVariant, RichRow, TextStyle, Tone, UiNode};

pub const PANEL_ID: &str = "plugin_manager_panel";
pub const PANEL_TITLE: &str = "Plugins";

pub const W_REFRESH: &str = "refresh";
pub const W_LOAD: &str = "load";
pub const W_UNLOAD: &str = "unload";
pub const W_RELOAD: &str = "reload";
pub const W_AUTO_RELOAD: &str = "auto_reload";

/// Renders the whole panel (under the state lock).
pub fn render() {
    crate::state::with(|s| {
        let root = tree(s);
        kroner_plugin_api::support::render(PANEL_ID, PANEL_TITLE, &root);
    });
}

fn type_chip(is_python: bool) -> String {
    if is_python {
        "Python".to_string()
    } else {
        "Rust".to_string()
    }
}

fn tree(s: &State) -> UiNode {
    let reg = &s.registry;
    // The "Reloaded" badge name, if one is still showing (3 s window).
    let reloaded = s
        .reloaded
        .as_ref()
        .filter(|(_, at)| at.elapsed() < RELOAD_BADGE)
        .map(|(name, _)| name.clone());

    // Available plugins -----------------------------------------------------
    let available_rows = reg
        .available
        .iter()
        .map(|e| {
            let (actions, last_cell) = if e.loaded {
                (Vec::new(), "Loaded".to_string())
            } else if e.pending {
                (Vec::new(), "Starting".to_string())
            } else {
                (vec![RichRow::action(W_LOAD, "Load", ButtonVariant::Primary)], String::new())
            };
            RichRow {
                cells: vec![type_chip(e.is_python), e.name.clone(), last_cell],
                actions,
                key: e.path.clone().into(),
            }
        })
        .collect();

    // Loaded plugins --------------------------------------------------------
    let loaded_rows = reg
        .loaded
        .iter()
        .map(|p| {
            let pid = p.pid.map(|pid| format!("pid {pid}")).unwrap_or_default();
            let mut details = if p.topics.is_empty() {
                pid
            } else {
                format!("{pid}  \u{b7}  topics: {}", p.topics.join(", "))
            };
            // Hot reload status appended to the details cell: a transient
            // "Reloaded" badge (3 s) or the ongoing "Reloading…" state.
            if p.reloading {
                details = with_status(details, "Reloading\u{2026}");
            } else if reloaded.as_deref() == Some(p.name.as_str()) {
                details = with_status(details, "Reloaded");
            }
            RichRow {
                cells: vec![type_chip(p.is_python), p.name.clone(), details],
                actions: vec![
                    RichRow::action(W_RELOAD, "Reload", ButtonVariant::Secondary),
                    RichRow::action(W_UNLOAD, "Unload", ButtonVariant::Danger),
                ],
                key: p.path.clone().into(),
            }
        })
        .collect();

    // Autostart list --------------------------------------------------------
    let autostart: Vec<(String, String)> = reg
        .autostart
        .iter()
        .enumerate()
        .map(|(i, path)| (format!("#{}", i + 1), path.clone()))
        .collect();

    let mut children = vec![
        UiNode::heading(PANEL_TITLE),
        UiNode::row(vec![
            UiNode::styled("Folder", TextStyle::Small),
            UiNode::styled(reg.folder.clone(), TextStyle::Mono),
            UiNode::button(W_REFRESH, "Refresh", ButtonVariant::Ghost),
            UiNode::Checkbox {
                id: W_AUTO_RELOAD.to_string(),
                label: "Auto Reload".to_string(),
                checked: reg.auto_reload,
            },
        ]),
    ];
    if !s.status.is_empty() {
        let tone = if s.status.starts_with("Error") {
            Tone::Danger
        } else {
            Tone::Success
        };
        children.push(UiNode::Badge {
            text: s.status.clone(),
            tone,
        });
    }

    children.push(UiNode::card(
        format!("Available ({})", reg.available.len()).as_str(),
        if reg.available.is_empty() {
            vec![UiNode::styled(
                "No plugins found. Put .dll / .so / .py files into the plugin folder.",
                TextStyle::Muted,
            )]
        } else {
            vec![UiNode::RichTable {
                columns: vec!["TYPE".to_string(), "NAME".to_string(), "STATUS".to_string()],
                rows: available_rows,
            }]
        },
    ));
    children.push(UiNode::card(
        format!("Loaded ({})", reg.loaded.len()).as_str(),
        if reg.loaded.is_empty() {
            vec![UiNode::styled("Nothing loaded yet.", TextStyle::Muted)]
        } else {
            vec![UiNode::RichTable {
                columns: vec!["TYPE".to_string(), "NAME".to_string(), "DETAILS".to_string()],
                rows: loaded_rows,
            }]
        },
    ));
    children.push(UiNode::card(
        format!("Autostart ({})", reg.autostart.len()).as_str(),
        vec![UiNode::KeyValue { items: autostart }],
    ));

    UiNode::column(children)
}

/// Appends a status word to the details cell.
fn with_status(details: String, status: &str) -> String {
    if details.is_empty() {
        status.to_string()
    } else {
        format!("{details}  \u{b7}  {status}")
    }
}
