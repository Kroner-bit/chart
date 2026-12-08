//! Saves and restores the workspace layouts (`workspaces.bin` next to the
//! executable). The arrangement of all tabs is stored, including plugin
//! panels and WebViews: when a plugin starts again it reuses the same panel
//! ids, so its windows return to the tab saved here.
//!
//! The file is binary because egui stores empty rectangles as infinities,
//! which JSON cannot represent.

use super::dock::{PanelTab, Workspace};
use egui_dock::DockState;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub name: String,
    pub dock: DockState<PanelTab>,
}

#[derive(Serialize, Deserialize)]
pub struct SavedLayout {
    pub active: usize,
    pub workspaces: Vec<SavedWorkspace>,
}

pub fn layout_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("workspaces.bin")))
        .unwrap_or_else(|| PathBuf::from("workspaces.bin"))
}

/// Serialises the current layouts. Returns `None` only if serialisation fails.
pub fn to_bytes(workspaces: &[Workspace], active: usize) -> Option<Vec<u8>> {
    let saved = SavedLayout {
        active,
        workspaces: workspaces
            .iter()
            .map(|ws| SavedWorkspace {
                name: ws.name.to_string(),
                dock: ws.dock.clone(),
            })
            .collect(),
    };
    bincode::serialize(&saved).ok()
}

/// Applies saved layouts onto `defaults`, matched by workspace name. Missing
/// or broken files leave the defaults untouched. Returns the active index.
pub fn apply(defaults: Vec<Workspace>) -> (Vec<Workspace>, usize) {
    let path = layout_path();
    let Ok(bytes) = std::fs::read(&path) else {
        return (defaults, 0);
    };
    let result = apply_bytes(defaults, &bytes);
    tracing::info!(path = %path.display(), "Workspace layouts restored");
    result
}

/// Like [`apply`], for layout bytes that are already in memory.
pub fn apply_bytes(mut defaults: Vec<Workspace>, bytes: &[u8]) -> (Vec<Workspace>, usize) {
    let saved: SavedLayout = match bincode::deserialize(bytes) {
        Ok(saved) => saved,
        Err(e) => {
            tracing::warn!(error = %e, "Workspace layout file is invalid, using defaults");
            return (defaults, 0);
        }
    };

    // Match by position, not by name: a workspace keeps its (renamed) name,
    // which is stored in the saved dock entry itself. Empty docks are
    // restored as-is: every panel is a plugin now, and a workspace without
    // loaded plugins is legitimately empty.
    for (ws, entry) in defaults.iter_mut().zip(saved.workspaces.iter()) {
        let mut dock = entry.dock.clone();
        renumber_tabs(&mut dock);
        ws.name = entry.name.clone();
        ws.dock = dock;
    }
    let active = saved.active.min(defaults.len().saturating_sub(1));
    (defaults, active)
}

/// Gives every restored tab a fresh id. Ids are per-process and must not
/// collide with ids created at runtime.
fn renumber_tabs(dock: &mut DockState<PanelTab>) {
    for (_, tab) in dock.iter_all_tabs_mut() {
        tab.uid = crate::kernel::dock::next_tab_uid();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::dock::{add_tab, default_workspaces, TabContent};

    #[test]
    fn saved_layout_restores_order_and_active_workspace() {
        let mut workspaces = default_workspaces();
        let before = workspaces[1].dock.iter_all_tabs().count();
        add_tab(
            &mut workspaces[1].dock,
            TabContent::PluginPanel {
                panel_id: "bus_inspector_panel".to_string(),
            },
        );
        let bytes = to_bytes(&workspaces, 2).expect("serialise");

        let (restored, active) = apply_bytes(default_workspaces(), &bytes);
        assert_eq!(active, 2);
        assert_eq!(restored.len(), 4);
        assert_eq!(restored[1].dock.iter_all_tabs().count(), before + 1);
    }

    #[test]
    fn plugin_tabs_survive_a_restart() {
        let mut workspaces = default_workspaces();
        add_tab(
            &mut workspaces[0].dock,
            TabContent::PluginPanel {
                panel_id: "py_demo_panel".to_string(),
            },
        );
        add_tab(
            &mut workspaces[0].dock,
            TabContent::WebView {
                panel_id: "demo_browser".to_string(),
                title: "Demo Browser".to_string(),
            },
        );
        let bytes = to_bytes(&workspaces, 0).expect("serialise");

        let (restored, _) = apply_bytes(default_workspaces(), &bytes);
        let runtime: Vec<_> = restored[0]
            .dock
            .iter_all_tabs()
            .filter(|(_, t)| matches!(t.content, TabContent::PluginPanel { .. } | TabContent::WebView { .. }))
            .map(|(_, t)| match &t.content {
                TabContent::PluginPanel { panel_id } => panel_id.clone(),
                TabContent::WebView { panel_id, .. } => panel_id.clone(),
            })
            .collect();
        assert_eq!(runtime, vec!["py_demo_panel".to_string(), "demo_browser".to_string()]);
        // Only the two plugin tabs are restored (the defaults start empty).
        assert_eq!(restored[0].dock.iter_all_tabs().count(), 2);
    }

    #[test]
    fn renamed_workspace_keeps_its_name() {
        let mut workspaces = default_workspaces();
        workspaces[2].name = "Trading".to_string();
        let bytes = to_bytes(&workspaces, 0).expect("serialise");

        let (restored, _) = apply_bytes(default_workspaces(), &bytes);
        assert_eq!(restored[2].name, "Trading");
        // The others are untouched.
        assert_eq!(restored[0].name, "Overview");
    }

    #[test]
    fn broken_file_falls_back_to_defaults() {
        let (restored, active) = apply_bytes(default_workspaces(), b"not a layout");
        assert_eq!(active, 0);
        assert_eq!(restored.len(), 4);
        assert_eq!(restored[0].name, "Overview");
    }

    #[test]
    fn restored_tabs_get_fresh_ids() {
        let bytes = to_bytes(&default_workspaces(), 0).expect("serialise");
        let (restored, _) = apply_bytes(default_workspaces(), &bytes);
        let mut ids: Vec<u64> = restored
            .iter()
            .flat_map(|ws| ws.dock.iter_all_tabs().map(|(_, t)| t.uid))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let total: usize = restored.iter().map(|ws| ws.dock.iter_all_tabs().count()).sum();
        assert_eq!(ids.len(), total);
    }
}
