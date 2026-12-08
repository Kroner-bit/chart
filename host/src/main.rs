mod bus;
mod logging;
mod plugin_manager;
mod process_monitor;
mod bus_graph;
mod layout;
mod session;
mod ui_kit;

use bus::{BusEvent, MessageBus, HOST_SENDER};
use crossbeam_channel::{unbounded, Receiver};
use eframe::egui;
use egui_dock::{DockArea, DockState, Node, NodeIndex, SurfaceIndex, TabIndex, TabViewer};
use plugin_api::{ui_event_topic, ButtonVariant, TextStyle, Tone, UiEvent, UiNode};
use plugin_manager::{available_plugins, plugin_dir, PluginEntry, PluginManager, UiCommand};
use process_monitor::ProcessRegistry;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};
use ui_kit::{color, Col, PanelState};
use wry::{PageLoadEvent, Rect as WryRect, WebView, WebViewBuilder};

/// Monotonic counter so every tab instance gets a unique, stable egui Id.
/// egui_dock's default `TabViewer::id` derives the Id from the tab *title*,
/// which collides (and errors) as soon as two tabs share a title.
static NEXT_TAB_UID: AtomicU64 = AtomicU64::new(1);

/// Incremented once per processed UI frame. The watchdog thread uses it to
/// detect main-thread stalls that happen inside the OS message loop, where
/// our own frame-time watchdog can never reach.
static UI_FRAME_COUNTER: AtomicU64 = AtomicU64::new(0);

fn next_tab_uid() -> u64 {
    NEXT_TAB_UID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
enum TabContent {
    ProcessMonitor,
    MessageBus,
    PluginManager,
    Logs,
    BusGraph,
    /// Native panel built by a plugin from the shared UI kit.
    PluginPanel { panel_id: String },
    WebView { panel_id: String, title: String },
}

impl TabContent {
    fn system_title(&self) -> &'static str {
        match self {
            TabContent::ProcessMonitor => "Processes",
            TabContent::MessageBus => "Message Bus",
            TabContent::PluginManager => "Plugins",
            TabContent::Logs => "Logs",
            TabContent::BusGraph => "Bus Graph",
            _ => "",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct PanelTab {
    uid: u64,
    content: TabContent,
}

impl PanelTab {
    fn new(content: TabContent) -> Self {
        Self {
            uid: next_tab_uid(),
            content,
        }
    }
}

/// A named dock layout, switched with its function key (F1-F4).
struct Workspace {
    name: String,
    key: egui::Key,
    dock: DockState<PanelTab>,
}

/// Builds a layout: `left` tabs in the main leaf, `right` tabs in a leaf split
/// off on the right (omitted when `right` is empty).
fn workspace(name: &str, key: egui::Key, left: Vec<TabContent>, right: Vec<TabContent>) -> Workspace {
    let mut dock = DockState::new(left.into_iter().map(PanelTab::new).collect());
    if !right.is_empty() {
        dock.main_surface_mut().split_right(
            NodeIndex::root(),
            0.6,
            right.into_iter().map(PanelTab::new).collect(),
        );
    }
    Workspace {
        name: name.to_string(),
        key,
        dock,
    }
}

/// Adds a tab to the focused leaf of the main surface (or the first leaf),
/// leaving the active tab unchanged.
fn add_tab(dock: &mut DockState<PanelTab>, content: TabContent) {
    let tab = PanelTab::new(content);
    let main = SurfaceIndex::main();
    let target = match dock.focused_leaf() {
        Some((s, n)) if s == main => Some(n),
        _ => {
            // Look up the first leaf by node index. The tree's storage order
            // is not its traversal order, so a position from `iter()` is NOT
            // a valid NodeIndex (indexing with it crashed on startup).
            let tree = dock.main_surface();
            (0..tree.len())
                .map(NodeIndex)
                .find(|&n| tree[n].is_leaf())
        }
    };
    if let Some(n) = target {
        if let Node::Leaf { tabs, .. } = &mut dock.main_surface_mut()[n] {
            tabs.push(tab);
            return;
        }
    }
    // Empty layout: there is no view to steal focus from.
    dock.main_surface_mut().push_to_first_leaf(tab);
}

fn default_workspaces() -> Vec<Workspace> {
    vec![
        workspace(
            "Overview",
            egui::Key::F1,
            vec![
                TabContent::BusGraph,
                TabContent::ProcessMonitor,
                TabContent::MessageBus,
                TabContent::Logs,
            ],
            vec![TabContent::PluginManager],
        ),
        workspace(
            "Plugins",
            egui::Key::F2,
            vec![TabContent::PluginManager],
            vec![TabContent::ProcessMonitor, TabContent::Logs],
        ),
        workspace(
            "Bus",
            egui::Key::F3,
            vec![TabContent::BusGraph],
            vec![TabContent::MessageBus],
        ),
        workspace(
            "Logs",
            egui::Key::F4,
            vec![TabContent::Logs],
            vec![TabContent::ProcessMonitor],
        ),
    ]
}

#[cfg(test)]
mod workspace_tests {
    use super::*;

    #[test]
    fn add_tab_works_without_a_focused_leaf() {
        // A fresh layout has no focused leaf. add_tab used to index the tree
        // with a traversal position, which panicked here.
        let mut ws = default_workspaces();
        let before: usize = ws.iter().map(|w| w.dock.iter_all_tabs().count()).sum();
        add_tab(&mut ws[0].dock, TabContent::MessageBus);
        let after: usize = ws.iter().map(|w| w.dock.iter_all_tabs().count()).sum();
        assert_eq!(after, before + 1);
    }

    #[test]
    fn add_tab_works_on_a_restored_layout() {
        // The crash was seen after a restart: a restored layout also starts
        // with no focused leaf.
        let bytes = layout::to_bytes(&default_workspaces(), 0).expect("serialise");
        let (mut ws, _) = layout::apply_bytes(default_workspaces(), &bytes);
        let before: usize = ws.iter().map(|w| w.dock.iter_all_tabs().count()).sum();
        add_tab(&mut ws[1].dock, TabContent::Logs);
        let after: usize = ws.iter().map(|w| w.dock.iter_all_tabs().count()).sum();
        assert_eq!(after, before + 1);
    }
}

/// Content of a plugin-built panel.
struct PluginPanel {
    owner: String,
    title: String,
    root: UiNode,
}

struct HostApp {
    workspaces: Vec<Workspace>,
    active_ws: usize,
    /// Last layout written to disk, and when the layout was last checked.
    last_layout_bytes: Vec<u8>,
    last_layout_check: Instant,
    /// A menu, popup or tooltip was open in the last finished frame.
    overlay_open: bool,
    /// Open state and draft text of the "Rename workspace" dialog.
    rename_open: bool,
    rename_draft: String,
    /// Menu entries the plugins registered in the Window menu.
    plugin_menu_items: Vec<(String, plugin_api::MenuItem)>,
    /// Plugin paths last written to the session file.
    last_session_json: String,
    /// Window-menu entry clicked this frame, handled after the menu closes.
    pending_menu_click: Option<plugin_api::MenuItem>,
    dock_style: egui_dock::Style,
    bus: MessageBus,
    processes: ProcessRegistry,
    plugin_manager: PluginManager,
    ui_rx: Receiver<UiCommand>,
    log_rx: Receiver<String>,
    log_path: PathBuf,
    log_lines: Vec<String>,
    bus_logs: Vec<BusEvent>,
    /// panel_id -> plugin panel content
    plugin_panels: HashMap<String, PluginPanel>,
    /// panel_id -> local widget state of the plugin panel
    panel_states: HashMap<String, PanelState>,
    /// Plugin panels whose tab the user closed: updates keep their content
    /// fresh but never re-open the tab (reopen from the Window menu).
    dismissed_panels: HashSet<String>,
    webviews: HashMap<String, WebView>,
    /// panel_id -> owning plugin name (for closing panels on unload)
    webview_owners: HashMap<String, String>,
    /// panel_id -> last known visibility state (to avoid redundant COM calls)
    webview_visible: HashMap<String, bool>,
    last_window_pos: Option<egui::Pos2>,
    /// Start of the previous update() call. The gap between two update()
    /// calls covers painting, SwapBuffers and OS message handling - the
    /// parts the in-update frame timer cannot see.
    last_update_start: Option<Instant>,
    pending_webviews: Vec<(String, String, String, bool)>,
    webview_rects: HashMap<String, [f64; 4]>,
    webview_bounds_last: HashMap<String, Instant>,
    window_had_focus: bool,
    available_plugins: Vec<PluginEntry>,
    bus_topic_input: String,
    bus_payload_input: String,
    bus_filter_topic: String,
    bus_filter_text: String,
    status_msg: String,
    /// Last status text seen, and when it appeared. Status messages expire.
    status_seen: String,
    status_at: Instant,
}

impl HostApp {
    fn new(log_rx: Receiver<String>, log_path: PathBuf, dock_style: egui_dock::Style) -> Self {
        let bus = MessageBus::new();
        let processes = ProcessRegistry::new();
        let (ui_tx, ui_rx) = unbounded();
        let plugin_manager = PluginManager::new(bus.clone(), processes.clone(), ui_tx);

        // Register the host itself in the process monitor
        processes.register(
            std::process::id(),
            "Host Kernel".to_string(),
            "System".to_string(),
        );

        // Refresh process metrics on a background thread. sysinfo's full
        // process refresh can take seconds on heavily loaded systems and must
        // never block the UI thread.
        {
            let processes = processes.clone();
            thread::spawn(move || loop {
                let metrics_ok = std::panic::catch_unwind(|| {
                    processes.refresh_metrics();
                });
                if metrics_ok.is_err() {
                    tracing::error!("Process metrics thread panicked, restarting loop");
                }
                thread::sleep(Duration::from_secs(1));
            });
        }


        // The fixed plugin folder lives next to the executable; create it
        // on first run and list whatever is inside.
        let (workspaces, active_ws) = layout::apply(default_workspaces());
        let _ = std::fs::create_dir_all(plugin_dir());
        let available_plugins = available_plugins();

        let mut app = Self {
            workspaces,
            active_ws,
            last_layout_bytes: Vec::new(),
            last_layout_check: Instant::now(),
            overlay_open: false,
            rename_open: false,
            rename_draft: String::new(),
            plugin_menu_items: Vec::new(),
            last_session_json: String::new(),
            pending_menu_click: None,
            dock_style,
            bus,
            processes,
            plugin_manager,
            ui_rx,
            log_rx,
            log_path,
            log_lines: Vec::new(),
            bus_logs: Vec::new(),
            plugin_panels: HashMap::new(),
            panel_states: HashMap::new(),
            dismissed_panels: HashSet::new(),
            webviews: HashMap::new(),
            webview_owners: HashMap::new(),
            webview_visible: HashMap::new(),
            last_window_pos: None,
            last_update_start: None,
            pending_webviews: Vec::new(),
            webview_rects: HashMap::new(),
            webview_bounds_last: HashMap::new(),
            window_had_focus: true,
            available_plugins,
            bus_topic_input: "demo.topic".to_string(),
            bus_payload_input: "{\"hello\":\"world\"}".to_string(),
            bus_filter_topic: String::new(),
            bus_filter_text: String::new(),
            status_msg: String::new(),
            status_seen: String::new(),
            status_at: Instant::now(),
        };

        // Plugins loaded last time start again with the host.
        let saved = session::load_default();
        if !saved.is_empty() {
            app.plugin_manager.set_autostart(saved);
            let started = app.plugin_manager.autostart();
            tracing::info!(started = started, "Plugin session restored");
        }
        app
    }

    /// Writes the layouts and the plugin session to disk when they changed.
    fn save_layouts(&mut self) {
        let Some(bytes) = layout::to_bytes(&self.workspaces, self.active_ws) else {
            return;
        };
        if bytes != self.last_layout_bytes {
            match std::fs::write(layout::layout_path(), &bytes) {
                Ok(()) => self.last_layout_bytes = bytes,
                Err(e) => tracing::warn!(error = %e, "Could not save workspace layouts"),
            }
        }

        // Plugins loaded this session, for the next start.
        let paths = self.plugin_manager.autostart_paths();
        if let Ok(json) = serde_json::to_string(&paths) {
            if json != self.last_session_json {
                session::save(&session::session_path(), &paths);
                self.last_session_json = json;
            }
        }
    }

    /// Finds a tab by content across ALL workspaces: returns the workspace
    /// index with the surface, node and tab location inside it.
    fn find_tab_by<F: Fn(&TabContent) -> bool>(
        &self,
        pred: F,
    ) -> Option<(usize, SurfaceIndex, NodeIndex, TabIndex)> {
        for (wi, ws) in self.workspaces.iter().enumerate() {
            for (si, surface) in ws.dock.iter_surfaces().enumerate() {
                for (ni, node) in surface.iter_nodes().enumerate() {
                    if let Node::Leaf { tabs, .. } = node {
                        for (ti, tab) in tabs.iter().enumerate() {
                            if pred(&tab.content) {
                                return Some((wi, SurfaceIndex(si), NodeIndex(ni), TabIndex(ti)));
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn dock(&self) -> &DockState<PanelTab> {
        &self.workspaces[self.active_ws].dock
    }

    fn dock_mut(&mut self) -> &mut DockState<PanelTab> {
        &mut self.workspaces[self.active_ws].dock
    }

    /// Makes `ws` the visible workspace.
    fn switch_workspace(&mut self, ws: usize) {
        if ws != self.active_ws && ws < self.workspaces.len() {
            self.active_ws = ws;
            tracing::info!(workspace = %self.workspaces[ws].name, "UI: workspace switched");
        }
    }

    /// Adds a tab WITHOUT activating or focusing it: background activity must
    /// never switch the view the user is looking at. The tab goes to the
    /// active workspace.
    fn add_tab_in_background(&mut self, content: TabContent) {
        add_tab(self.dock_mut(), content);
    }

    /// Ensures a tab exists somewhere (any workspace), never focusing it.
    fn ensure_tab(&mut self, content: TabContent, pred: impl Fn(&TabContent) -> bool) {
        if self.find_tab_by(pred).is_none() {
            self.add_tab_in_background(content);
        }
    }

    /// Explicit user request (Window menu): show the tab, switching to its
    /// workspace if needed, and focus it.
    fn open_or_focus(&mut self, content: TabContent) {
        let probe = content.clone();
        if self.find_tab_by(|c| c == &probe).is_none() {
            self.add_tab_in_background(content);
        }
        if let Some((ws, surface, node, tab)) = self.find_tab_by(|c| c == &probe) {
            self.active_ws = ws;
            let dock = self.dock_mut();
            dock.set_active_tab((surface, node, tab));
            dock.set_focused_node_and_surface((surface, node));
        }
    }
    /// Spawns the UI-thread watchdog. Every 2 seconds it checks whether the
    /// frame counter advanced; if not, it nudges the UI with a repaint request
    /// and checks again. Two consecutive misses (>= 4 s with no frames) means
    /// the main thread is blocked inside the OS message loop.
    fn spawn_ui_watchdog(ctx: egui::Context) {
        thread::spawn(move || {
            let mut last_seen = UI_FRAME_COUNTER.load(Ordering::Relaxed);
            loop {
                thread::sleep(Duration::from_secs(2));
                let current = UI_FRAME_COUNTER.load(Ordering::Relaxed);
                if current != last_seen {
                    last_seen = current;
                    continue;
                }
                ctx.request_repaint();
                thread::sleep(Duration::from_secs(2));
                let current = UI_FRAME_COUNTER.load(Ordering::Relaxed);
                if current != last_seen {
                    last_seen = current;
                    tracing::debug!("Watchdog: UI was idle, repaint request unblocked it");
                    continue;
                }
                tracing::error!(
                    "Watchdog: UI THREAD STALLED for >=4s - no frames processed despite repaint requests. \
                     The block is inside the OS message loop / a native call, not in the Rust UI code."
                );
                last_seen = current;
            }
        });
    }

    fn drain_events(&mut self, frame: &eframe::Frame) {
        while let Ok(line) = self.log_rx.try_recv() {
            self.log_lines.push(line.trim_end().to_string());
            if self.log_lines.len() > 2000 {
                self.log_lines.remove(0);
            }
        }

        while let Ok(ev) = self.bus.ui_log_rx.try_recv() {
            self.bus_logs.push(ev);
            if self.bus_logs.len() > 300 {
                self.bus_logs.remove(0);
            }
        }

        while let Ok(cmd) = self.ui_rx.try_recv() {
            match cmd {
                UiCommand::RenderPanel {
                    owner,
                    panel_id,
                    title,
                    root,
                } => {
                    tracing::debug!(owner = %owner, panel_id = %panel_id, "UI: RenderPanel command");
                    let is_new = !self.plugin_panels.contains_key(&panel_id);
                    self.plugin_panels.insert(
                        panel_id.clone(),
                        PluginPanel { owner, title, root },
                    );
                    if is_new {
                        self.dismissed_panels.remove(&panel_id);
                    }
                    if !self.dismissed_panels.contains(&panel_id) {
                        let pid = panel_id.clone();
                        self.ensure_tab(TabContent::PluginPanel { panel_id }, move |c| {
                            matches!(c, TabContent::PluginPanel { panel_id } if panel_id == &pid)
                        });
                    }
                }
                UiCommand::OpenWebview {
                    owner,
                    panel_id,
                    title,
                    url_or_html,
                    is_html,
                } => {
                    tracing::info!(
                        panel_id = %panel_id,
                        title = %title,
                        owner = %owner,
                        kind = if is_html { "html" } else { "url" },
                        "UI: OpenWebview command"
                    );
                    self.webview_owners.insert(panel_id.clone(), owner);
                    let pid = panel_id.clone();
                    self.ensure_tab(
                        TabContent::WebView {
                            panel_id: panel_id.clone(),
                            title: title.clone(),
                        },
                        move |c| matches!(c, TabContent::WebView { panel_id, .. } if panel_id == &pid),
                    );
                    // Only create the underlying WebView once per panel_id;
                    // reopening an existing tab must reuse the live instance.
                    if !self.webviews.contains_key(&panel_id) {
                        self.pending_webviews
                            .push((panel_id, title, url_or_html, is_html));
                    }
                }
                UiCommand::ClosePanel { owner, panel_id } => {
                    tracing::info!(owner = %owner, panel_id = %panel_id, "UI: ClosePanel command");
                    self.close_panels(&owner, Some(&panel_id));
                }
                UiCommand::ClosePluginPanels { owner } => {
                    tracing::info!(owner = %owner, "UI: ClosePluginPanels command");
                    self.close_panels(&owner, None);
                }
                UiCommand::PluginExited { owner, pid } => {
                    self.plugin_menu_items.retain(|(o, _)| o != &owner);
                    if self.plugin_manager.forget(&owner, pid) {
                        self.close_panels(&owner, None);
                    }
                }
                UiCommand::MenuItem {
                    owner,
                    item_id,
                    label,
                    panel_id,
                } => {
                    tracing::info!(owner = %owner, item = %item_id, label = %label, "UI: plugin menu item registered");
                    let item = plugin_api::MenuItem {
                        item_id,
                        label,
                        panel_id,
                    };
                    // One entry per (plugin, item id): a restarted plugin replaces its old one.
                    self.plugin_menu_items.retain(|(o, i)| !(o == &owner && i.item_id == item.item_id));
                    self.plugin_menu_items.push((owner, item));
                }
            }
        }

        // Create any pending WebView2 child windows
        for (panel_id, _title, url_or_html, is_html) in self.pending_webviews.drain(..) {
            let builder = if is_html {
                WebViewBuilder::new().with_html(url_or_html)
            } else {
                WebViewBuilder::new().with_url(url_or_html)
            };
            let panel_for_log = panel_id.clone();
            let builder = builder.with_on_page_load_handler(move |ev, url| {
                let kind = match ev {
                    PageLoadEvent::Started => "started",
                    PageLoadEvent::Finished => "finished",
                };
                tracing::info!(panel_id = %panel_for_log, kind = kind, url = %url, "WebView2 page load");
            });
            let panel_for_title = panel_id.clone();
            let builder = builder.with_document_title_changed_handler(move |title| {
                tracing::debug!(panel_id = %panel_for_title, title = %title, "WebView2 document title changed");
            });
            match builder.build_as_child(frame) {
                Ok(wv) => {
                    tracing::info!(panel_id = %panel_id, "UI: WebView2 panel created");
                    // Start hidden; visibility sync shows it only while its tab is active.
                    let _ = wv.set_visible(false);
                    self.webview_visible.insert(panel_id.clone(), false);
                    self.webviews.insert(panel_id, wv);
                }
                Err(e) => {
                    tracing::error!(panel_id = %panel_id, error = %e, "UI: failed to create WebView2 panel");
                }
            }
        }
    }

    /// Closes panels owned by `owner`: one panel if `only` is given, all of
    /// them otherwise. Covers plugin-built panels and WebViews.
    fn close_panels(&mut self, owner: &str, only: Option<&str>) {
        let matches_id = |id: &str| only.map_or(true, |o| o == id);
        let had_panels = self.plugin_panels.values().any(|p| p.owner == owner)
            || self.webview_owners.values().any(|o| o == owner);
        let plugin_ids: HashSet<String> = self
            .plugin_panels
            .iter()
            .filter(|(id, p)| p.owner == owner && matches_id(id))
            .map(|(id, _)| id.clone())
            .collect();
        let webview_ids: HashSet<String> = self
            .webview_owners
            .iter()
            .filter(|(id, o)| o.as_str() == owner && matches_id(id))
            .map(|(id, _)| id.clone())
            .collect();

        for ws in self.workspaces.iter_mut() {
            for (_, node) in ws.dock.iter_all_nodes_mut() {
                if let Node::Leaf { tabs, active, .. } = node {
                    let before = tabs.len();
                    tabs.retain(|t| match &t.content {
                        TabContent::PluginPanel { panel_id } => !plugin_ids.contains(panel_id),
                        TabContent::WebView { panel_id, .. } => !webview_ids.contains(panel_id),
                        _ => true,
                    });
                    if tabs.len() != before && active.0 >= tabs.len() {
                        *active = TabIndex(tabs.len().saturating_sub(1));
                    }
                }
            }
        }

        for id in &plugin_ids {
            self.plugin_panels.remove(id);
            self.panel_states.remove(id);
            self.dismissed_panels.remove(id);
        }
        // Closing everything of a plugin (unload, exit) drops its menu entries.
        if only.is_none() && had_panels {
            self.plugin_menu_items.retain(|(o, _)| o != owner);
        }
        for id in &webview_ids {
            if self.webviews.remove(id).is_some() {
                tracing::info!(owner = %owner, panel_id = %id, "UI: WebView2 closed");
            }
            self.webview_owners.remove(id);
            self.webview_rects.remove(id);
            self.webview_bounds_last.remove(id);
            self.webview_visible.remove(id);
        }
        tracing::info!(
            owner = %owner,
            plugin_panels = plugin_ids.len(),
            webviews = webview_ids.len(),
            "UI: panels closed"
        );
    }

    /// True while any egui menu, popup, dropdown or tooltip is open. Checked
    /// at the END of a frame, so it reflects what the frame opened.
    fn any_overlay_open(&self) -> bool {
        self.overlay_open
    }

    /// Remembers whether the frame that just finished left a menu open.
    /// Remembers whether the frame that just finished left a menu open.
    /// egui draws menus, dropdowns and dialogs on the Foreground and Middle
    /// layers; tooltips (Tooltip order) are ignored so the WebView does not
    /// flicker when the pointer rests on a widget.
    fn note_overlay_state(&mut self, ctx: &egui::Context) {
        let is_overlay = |l: egui::LayerId| matches!(l.order, egui::Order::Foreground | egui::Order::Middle);
        let pointer_pos = ctx.input(|i| i.pointer.latest_pos());
        self.overlay_open = ctx.memory(|m| {
            m.areas().visible_layer_ids().iter().any(|l| is_overlay(*l))
                || pointer_pos.and_then(|p| m.layer_id_at(p)).is_some_and(is_overlay)
        });
    }

    /// Syncs WebView2 child-window visibility with tab visibility: a WebView
    /// is shown only while its tab is the active tab of its leaf, no floating
    /// dock window exists, no menu or dialog is open, and the main window is
    /// not being moved/resized. The WebView is a native child window and
    /// always draws ABOVE the egui surface, so it would cover any egui menu.
    fn sync_webview_visibility(&mut self, window_moving: bool) {
        // Only the active workspace can show webviews; the others are hidden.
        let dock = self.dock();
        let overlay_open = self.any_overlay_open();
        let any_window = dock
            .iter_surfaces()
            .any(|s| matches!(s, egui_dock::Surface::Window(_, _)));

        let mut visible_ids: HashSet<String> = HashSet::new();
        if !any_window && !window_moving && !overlay_open {
            for (_, node) in dock.iter_all_nodes() {
                if let Node::Leaf { tabs, active, .. } = node {
                    if let Some(tab) = tabs.get(active.0) {
                        if let TabContent::WebView { panel_id, .. } = &tab.content {
                            visible_ids.insert(panel_id.clone());
                        }
                    }
                }
            }
        }

        for (panel_id, wv) in self.webviews.iter() {
            let desired = visible_ids.contains(panel_id);
            let current = self.webview_visible.get(panel_id).copied().unwrap_or(true);
            if desired != current {
                let _ = wv.set_visible(desired);
                tracing::debug!(panel_id = %panel_id, visible = desired, "UI: WebView2 visibility changed");
                self.webview_visible.insert(panel_id.clone(), desired);
            }
        }
    }

    /// Housekeeping after the dock was drawn: drop WebViews whose tab was
    /// closed, and remember plugin panels the user closed.
    fn cleanup_closed_tabs(&mut self) {
        let mut open_webviews: HashSet<String> = HashSet::new();
        let mut open_panels: HashSet<String> = HashSet::new();
        for (_, tab) in self.workspaces.iter().flat_map(|ws| ws.dock.iter_all_tabs()) {
            match &tab.content {
                TabContent::WebView { panel_id, .. } => {
                    open_webviews.insert(panel_id.clone());
                }
                TabContent::PluginPanel { panel_id } => {
                    open_panels.insert(panel_id.clone());
                }
                _ => {}
            }
        }
        self.webviews.retain(|id, _| {
            let keep = open_webviews.contains(id);
            if !keep {
                tracing::debug!(panel_id = %id, "UI: WebView2 instance dropped (tab closed)");
            }
            keep
        });
        self.webview_rects.retain(|id, _| open_webviews.contains(id));
        self.webview_bounds_last.retain(|id, _| open_webviews.contains(id));
        self.webview_visible.retain(|id, _| open_webviews.contains(id));

        for id in self.plugin_panels.keys() {
            if !open_panels.contains(id) && self.dismissed_panels.insert(id.clone()) {
                tracing::debug!(panel_id = %id, "UI: plugin panel closed by user (kept, reopen from Window menu)");
            }
        }
    }

    /// Publishes collected plugin-panel interactions on the bus.
    fn publish_ui_events(&mut self, events: Vec<UiEvent>) {
        for ev in events {
            tracing::debug!(panel_id = %ev.panel_id, widget = %ev.widget_id, kind = %ev.kind, "UI: plugin panel event");
            if let Ok(payload) = serde_json::to_vec(&ev) {
                self.bus
                    .publish(HOST_SENDER.to_string(), ui_event_topic(&ev.panel_id), payload);
            }
        }
    }

    fn menu_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("top_menu_bar")
            .frame(
                egui::Frame::none()
                    .fill(color::BG)
                    .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
            )
            .show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.label(egui::RichText::new("Modular Host").strong().color(color::FG));
                    ui.add_space(12.0);
                    ui.menu_button("Workspace", |ui| {
                        ui.set_min_width(200.0);
                        let active = self.active_ws;
                        let mut chosen = None;
                        for (i, ws) in self.workspaces.iter().enumerate() {
                            let label = format!("F{}   {}", i + 1, ws.name);
                            if ui.selectable_label(i == active, label).clicked() {
                                chosen = Some(i);
                                ui.close_menu();
                            }
                        }
                        if let Some(i) = chosen {
                            self.switch_workspace(i);
                        }
                        ui.separator();
                        if ui.button("Rename current…").clicked() {
                            self.rename_draft = self.workspaces[self.active_ws].name.clone();
                            self.rename_open = true;
                            ui.close_menu();
                        }
                    });
                    ui.menu_button("Window", |ui| {
                        ui.set_min_width(200.0);
                        for content in [
                            TabContent::BusGraph,
                            TabContent::ProcessMonitor,
                            TabContent::MessageBus,
                            TabContent::PluginManager,
                            TabContent::Logs,
                        ] {
                            if ui.button(content.system_title()).clicked() {
                                self.open_or_focus(content);
                                ui.close_menu();
                            }
                        }
                        if !self.plugin_panels.is_empty() {
                            ui.separator();
                            ui.label(egui::RichText::new("Plugin panels").small().color(color::MUTED));
                            let mut panels: Vec<(String, String, String)> = self
                                .plugin_panels
                                .iter()
                                .map(|(id, p)| (id.clone(), p.title.clone(), p.owner.clone()))
                                .collect();
                            panels.sort();
                            for (id, title, owner) in panels {
                                if ui.button(format!("{title}  ·  {owner}")).clicked() {
                                    self.dismissed_panels.remove(&id);
                                    self.open_or_focus(TabContent::PluginPanel { panel_id: id });
                                    ui.close_menu();
                                }
                            }
                        }
                        // Entries the plugins registered themselves.
                        if !self.plugin_menu_items.is_empty() {
                            ui.separator();
                            ui.label(egui::RichText::new("Plugin menu").small().color(color::MUTED));
                            let mut items = self.plugin_menu_items.clone();
                            items.sort_by(|a, b| (&a.0, &a.1.label).cmp(&(&b.0, &b.1.label)));
                            for (owner, item) in items {
                                if ui.button(format!("{}  ·  {owner}", item.label)).clicked() {
                                    self.pending_menu_click = Some(item);
                                    ui.close_menu();
                                }
                            }
                        }
                    });
                });
            });
    }

    /// "Rename workspace" dialog. Enter or OK saves a non-empty name.
    fn rename_dialog(&mut self, ctx: &egui::Context) {
        if !self.rename_open {
            return;
        }
        let mut close = false;
        let mut save = false;
        let mut open = true;
        egui::Window::new("Rename workspace")
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.rename_draft)
                        .hint_text("Workspace name")
                        .margin(egui::Margin::symmetric(8.0, 5.0))
                        .desired_width(240.0),
                );
                if response.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        save = true;
                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        close = true;
                    }
                }
                if !response.has_focus() && !response.lost_focus() {
                    response.request_focus();
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let empty = self.rename_draft.trim().is_empty();
                    if ui.add_enabled(!empty, egui::Button::new("OK")).clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if !open {
            close = true;
        }
        if save && !close {
            let name = self.rename_draft.trim().to_string();
            if !name.is_empty() {
                tracing::info!(workspace = %name, "UI: workspace renamed");
                self.workspaces[self.active_ws].name = name;
            }
            close = true;
        }
        if close {
            self.rename_open = false;
        }
    }

    fn status_bar(&self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(
                egui::Frame::none()
                    .fill(color::BG)
                    .inner_margin(egui::Margin::symmetric(10.0, 4.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let muted = |t: String| egui::RichText::new(t).small().color(color::MUTED);
                    ui.label(muted(format!(
                        "F{} {}",
                        self.active_ws + 1,
                        self.workspaces[self.active_ws].name.as_str()
                    )));
                    ui.label(muted("·".into()));
                    ui.label(muted(format!("{} plugins loaded", self.plugin_manager.loaded.len())));
                    ui.label(muted("·".into()));
                    ui.label(muted(format!("{} processes", self.processes.list().len())));
                    ui.label(muted("·".into()));
                    ui.label(muted(format!("{} bus messages", self.bus_logs.len())));
                });
            });
    }
}

struct AppTabViewer<'a> {
    processes: &'a ProcessRegistry,
    bus: &'a MessageBus,
    plugin_manager: &'a mut PluginManager,
    bus_logs: &'a mut Vec<BusEvent>,
    plugin_panels: &'a HashMap<String, PluginPanel>,
    panel_states: &'a mut HashMap<String, PanelState>,
    ui_events: &'a mut Vec<UiEvent>,
    webviews: &'a mut HashMap<String, WebView>,
    available_plugins: &'a mut Vec<PluginEntry>,
    bus_topic_input: &'a mut String,
    bus_payload_input: &'a mut String,
    bus_filter_topic: &'a mut String,
    bus_filter_text: &'a mut String,
    status_msg: &'a mut String,
    log_lines: &'a mut Vec<String>,
    log_path: &'a PathBuf,
    webview_rects: &'a mut HashMap<String, [f64; 4]>,
    webview_bounds_last: &'a mut HashMap<String, Instant>,
    pixels_per_point: f32,
}

impl<'a> TabViewer for AppTabViewer<'a> {
    type Tab = PanelTab;

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        match &tab.content {
            TabContent::PluginPanel { panel_id } => self
                .plugin_panels
                .get(panel_id)
                .map(|p| p.title.clone())
                .unwrap_or_else(|| panel_id.clone())
                .into(),
            TabContent::WebView { title, .. } => title.clone().into(),
            other => other.system_title().into(),
        }
    }

    /// Unique egui Id per tab instance: two tabs with the same title
    /// (e.g. two Plugin Managers) must never share an Id.
    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::new(("host_tab", tab.uid))
    }

    /// Native WebView2 child windows cannot be dragged out of the dock into
    /// floating window surfaces: they are positioned relative to the main window.
    fn allowed_in_windows(&self, tab: &mut Self::Tab) -> bool {
        !matches!(tab.content, TabContent::WebView { .. })
    }

    fn scroll_bars(&self, tab: &Self::Tab) -> [bool; 2] {
        match tab.content {
            // These manage their own scrolling / sizing.
            TabContent::WebView { .. } | TabContent::Logs => [false, false],
            _ => [false, true],
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Self::Tab) {
        // Scope every widget Id to this tab instance so duplicated tabs
        // can't collide.
        let uid = tab.uid;
        ui.push_id(uid, |ui| match &tab.content {
            TabContent::ProcessMonitor => self.show_process_monitor(ui),
            TabContent::MessageBus => self.show_message_bus(ui),
            TabContent::PluginManager => self.show_plugin_manager(ui),
            TabContent::Logs => self.show_logs(ui),
            TabContent::BusGraph => self.show_bus_graph(ui),
            TabContent::PluginPanel { panel_id } => self.show_plugin_panel(ui, panel_id),
            TabContent::WebView { panel_id, .. } => self.show_webview(ui, panel_id),
        });
    }
}

enum RowAction {
    None,
    Kill(u32),
    Unload(PathBuf),
}

fn status_banner(ui: &mut egui::Ui, msg: &str) {
    if msg.is_empty() {
        return;
    }
    let tone = if msg.starts_with("Error") {
        Tone::Danger
    } else {
        Tone::Success
    };
    ui_kit::banner(ui, msg, tone);
}

impl<'a> AppTabViewer<'a> {
    fn unload(&mut self, path: &std::path::Path) {
        match self.plugin_manager.unload_plugin(path) {
            Ok(()) => {
                *self.status_msg = format!(
                    "Plugin '{}' unloaded",
                    path.file_stem().unwrap_or_default().to_string_lossy()
                )
            }
            Err(e) => *self.status_msg = format!("Error: {e}"),
        }
    }

    fn show_process_monitor(&mut self, ui: &mut egui::Ui) {
        ui_kit::page_header(ui, "Processes", "Host process, Python plugins and in-process DLL modules");
        status_banner(ui, self.status_msg);

        struct Row {
            pid: u32,
            name: String,
            parent: String,
            /// `None` for in-process DLL plugins: the OS cannot attribute
            /// CPU or memory to a module that shares the host's process.
            cpu: Option<f32>,
            ram_kb: Option<u64>,
            status: String,
            action: RowAction,
        }
        let host_pid = std::process::id();
        let procs = self.processes.list();
        // Plugin processes get a proper Unload (shutdown + cleanup); any other
        // process gets Kill. The host itself has no action.
        let plugin_paths: HashMap<u32, PathBuf> = self
            .plugin_manager
            .loaded
            .iter()
            .filter_map(|p| p.pid.map(|pid| (pid, p.path.clone())))
            .collect();
        let rows: Vec<Row> = procs
            .into_iter()
            .map(|p| {
                let action = if p.pid == host_pid {
                    RowAction::None
                } else if let Some(path) = plugin_paths.get(&p.pid) {
                    RowAction::Unload(path.clone())
                } else {
                    RowAction::Kill(p.pid)
                };
                Row {
                    action,
                    pid: p.pid,
                    name: p.name,
                    parent: p.parent_plugin,
                    cpu: Some(p.cpu_usage),
                    ram_kb: Some(p.memory_kb),
                    status: p.status,
                }
            })
            .collect();

        let mut clicked: Option<usize> = None;
        ui_kit::card(ui, None, |ui| {
            ui_kit::data_table(
                ui,
                "proc_table",
                &[
                    ("PID", Col::Auto(56.0)),
                    ("NAME", Col::Initial(220.0)),
                    ("PARENT", Col::Initial(150.0)),
                    ("CPU", Col::Auto(56.0)),
                    ("MEMORY", Col::Auto(80.0)),
                    ("STATUS", Col::Auto(80.0)),
                    ("", Col::Fill),
                ],
                rows.len(),
                |i, row| {
                    let r = &rows[i];
                    row.col(|ui| {
                        ui_kit::text(ui, r.pid.to_string(), TextStyle::Mono);
                    });
                    row.col(|ui| {
                        ui_kit::text(ui, r.name.clone(), TextStyle::Normal);
                    });
                    row.col(|ui| {
                        ui_kit::text(ui, r.parent.clone(), TextStyle::Muted);
                    });
                    row.col(|ui| {
                        match r.cpu {
                        Some(c) => ui_kit::text(ui, format!("{c:.1}%"), TextStyle::Normal),
                        None => ui_kit::text(ui, "in-process", TextStyle::Muted),
                    };
                    });
                    row.col(|ui| {
                        match r.ram_kb {
                        Some(kb) => ui_kit::text(ui, format!("{:.1} MB", kb as f64 / 1024.0), TextStyle::Normal),
                        None => ui_kit::text(ui, "shared", TextStyle::Muted),
                    };
                    });
                    row.col(|ui| {
                        let (label, tone) = if r.status.contains("Run") {
                            ("Running", Tone::Success)
                        } else if r.status == "Exited" {
                            ("Exited", Tone::Danger)
                        } else {
                            (r.status.as_str(), Tone::Neutral)
                        };
                        ui_kit::badge(ui, label, tone);
                    });
                    row.col(|ui| match &r.action {
                        RowAction::Kill(_) => {
                            if ui_kit::button(ui, "Kill", ButtonVariant::Danger).clicked() {
                                clicked = Some(i);
                            }
                        }
                        RowAction::Unload(_) => {
                            if ui_kit::button(ui, "Unload", ButtonVariant::Secondary).clicked() {
                                clicked = Some(i);
                            }
                        }
                        RowAction::None => {}
                    });
                },
            );
        });

        if let Some(i) = clicked {
            match &rows[i].action {
                RowAction::Kill(pid) => {
                    tracing::info!(pid = *pid, name = %rows[i].name, "UI: Kill button clicked");
                    self.processes.kill_process(*pid);
                }
                RowAction::Unload(path) => {
                    tracing::info!(plugin = %rows[i].name, "UI: Unload button clicked (process monitor)");
                    let path = path.clone();
                    self.unload(&path);
                }
                RowAction::None => {}
            }
        }
    }

    fn show_bus_graph(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.bus.snapshot();
        bus_graph::show(ui, &snapshot);
    }

    fn show_message_bus(&mut self, ui: &mut egui::Ui) {
        ui_kit::page_header(ui, "Message Bus", "Publish messages and inspect traffic between plugins");

        // Collect all known topics (active subscriptions + bus traffic + recent logs).
        let mut topic_subs: HashMap<String, usize> = self.bus.known_topics().into_iter().collect();
        for ev in self.bus_logs.iter() {
            topic_subs.entry(ev.topic.clone()).or_insert(0);
        }
        let mut all_topics: Vec<(String, usize)> = topic_subs.into_iter().collect();
        // Put non-UI-event topics with active subscribers first, then alphabetical.
        all_topics.sort_by(|a, b| {
            let a_ui = a.0.starts_with(plugin_api::UI_EVENT_TOPIC_PREFIX);
            let b_ui = b.0.starts_with(plugin_api::UI_EVENT_TOPIC_PREFIX);
            a_ui.cmp(&b_ui)
                .then_with(|| (b.1 > 0).cmp(&(a.1 > 0)))
                .then_with(|| a.0.cmp(&b.0))
        });

        let mut publish_now = false;
        ui_kit::card(ui, Some("Publish"), |ui| {
            ui_kit::text(ui, "Topic", TextStyle::Small);
            ui.horizontal(|ui| {
                let picker_w = 155.0;
                let input_w = (ui.available_width() - picker_w - 8.0).max(120.0);
                let topic_resp = ui.add(
                    egui::TextEdit::singleline(self.bus_topic_input)
                        .hint_text("e.g. demo.topic")
                        .margin(egui::Margin::symmetric(8.0, 5.0))
                        .desired_width(input_w),
                );
                if topic_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    publish_now = true;
                }

                egui::ComboBox::from_id_salt("bus_topic_picker")
                    .width(picker_w)
                    .selected_text("Pick topic…")
                    .show_ui(ui, |ui| {
                        if all_topics.is_empty() {
                            ui_kit::text(ui, "No active topics yet", TextStyle::Muted);
                        } else {
                            for (topic, subs) in &all_topics {
                                let label = if *subs > 0 {
                                    format!("{topic}  ({subs} sub)")
                                } else {
                                    topic.clone()
                                };
                                if ui
                                    .selectable_label(self.bus_topic_input == topic, label)
                                    .clicked()
                                {
                                    *self.bus_topic_input = topic.clone();
                                }
                            }
                        }
                    });
            });

            // Quick-select chips for the most relevant topics.
            if !all_topics.is_empty() {
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(5.0, 4.0);
                    for (topic, subs) in all_topics.iter().take(10) {
                        let selected = self.bus_topic_input == topic;
                        let border = if selected {
                            color::ACCENT
                        } else if *subs > 0 {
                            color::INFO.gamma_multiply(0.7)
                        } else {
                            color::LINE
                        };
                        let fill = if selected {
                            color::ACCENT.gamma_multiply(0.22)
                        } else {
                            color::BG
                        };
                        let text_color = if selected { color::ACCENT } else { color::FG };
                        let chip_label = if *subs > 0 {
                            format!("{topic} ({subs})")
                        } else {
                            topic.clone()
                        };
                        let btn = egui::Button::new(
                            egui::RichText::new(chip_label).size(11.5).color(text_color),
                        )
                        .fill(fill)
                        .stroke(egui::Stroke::new(1.0_f32, border))
                        .rounding(0.0);
                        if ui.add(btn).clicked() {
                            *self.bus_topic_input = topic.clone();
                        }
                    }
                });
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui_kit::text(ui, "Payload (JSON or text)", TextStyle::Small);
                let trimmed = self.bus_payload_input.trim();
                if !trimmed.is_empty() {
                    if serde_json::from_str::<serde_json::Value>(trimmed).is_ok() {
                        ui_kit::badge(ui, "JSON", Tone::Success);
                    } else if trimmed.starts_with('{') || trimmed.starts_with('[') {
                        ui_kit::badge(ui, "Invalid JSON", Tone::Warning);
                    } else {
                        ui_kit::badge(ui, "Text", Tone::Neutral);
                    }
                }
            });
            let payload_resp = ui.add(
                egui::TextEdit::singleline(self.bus_payload_input)
                    .font(egui::TextStyle::Monospace)
                    .hint_text("{\"key\": \"value\"}")
                    .margin(egui::Margin::symmetric(8.0, 5.0))
                    .desired_width(ui.available_width()),
            );
            if payload_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                publish_now = true;
            }

            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui_kit::button(ui, "Publish", ButtonVariant::Primary).clicked() {
                    publish_now = true;
                }
                if ui_kit::button(ui, "{}", ButtonVariant::Secondary)
                    .on_hover_text("Insert empty JSON object")
                    .clicked()
                {
                    *self.bus_payload_input = "{}".to_string();
                }
                if ui_kit::button(ui, "Clear", ButtonVariant::Ghost).clicked() {
                    self.bus_payload_input.clear();
                }
            });
        });

        if publish_now && !self.bus_topic_input.trim().is_empty() {
            self.bus.publish(
                HOST_SENDER.to_string(),
                self.bus_topic_input.trim().to_string(),
                self.bus_payload_input.as_bytes().to_vec(),
            );
        }

        ui.add_space(4.0);

        let topic_needle = self.bus_filter_topic.as_str();
        let text_needle = self.bus_filter_text.trim().to_lowercase();
        let filtered_indices: Vec<usize> = self
            .bus_logs
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, ev)| topic_needle.is_empty() || ev.topic == topic_needle)
            .filter(|(_, ev)| {
                if text_needle.is_empty() {
                    return true;
                }
                ev.sender.to_lowercase().contains(&text_needle)
                    || ev.topic.to_lowercase().contains(&text_needle)
                    || String::from_utf8_lossy(&ev.payload)
                        .to_lowercase()
                        .contains(&text_needle)
            })
            .map(|(idx, _)| idx)
            .collect();

        let title = if filtered_indices.len() == self.bus_logs.len() {
            format!("Recent messages ({})", self.bus_logs.len())
        } else {
            format!(
                "Recent messages ({}/{})",
                filtered_indices.len(),
                self.bus_logs.len()
            )
        };

        let mut clear_logs = false;
        let mut reuse_msg: Option<(String, String)> = None;
        let mut resend_msg: Option<(String, Vec<u8>)> = None;

        ui_kit::card_with_actions(
            ui,
            &title,
            |ui| {
                if ui_kit::button(ui, "Clear", ButtonVariant::Ghost).clicked() {
                    clear_logs = true;
                }
                ui.add(
                    egui::TextEdit::singleline(self.bus_filter_text)
                        .hint_text("Filter…")
                        .margin(egui::Margin::symmetric(6.0, 3.0))
                        .desired_width(130.0),
                );
                let filter_label = if self.bus_filter_topic.is_empty() {
                    "All topics".to_string()
                } else {
                    self.bus_filter_topic.clone()
                };
                egui::ComboBox::from_id_salt("bus_log_topic_filter")
                    .width(150.0)
                    .selected_text(filter_label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            self.bus_filter_topic,
                            String::new(),
                            "All topics",
                        );
                        for (topic, _) in &all_topics {
                            ui.selectable_value(
                                self.bus_filter_topic,
                                topic.clone(),
                                topic.as_str(),
                            );
                        }
                    });
            },
            |ui| {
                if filtered_indices.is_empty() {
                    let msg = if self.bus_logs.is_empty() {
                        "No messages yet."
                    } else {
                        "No messages match the current filter."
                    };
                    ui_kit::empty_state(ui, msg);
                    return;
                }
                let logs = &*self.bus_logs;
                ui_kit::data_table(
                    ui,
                    "bus_table",
                    &[
                        ("SENDER", Col::Initial(120.0)),
                        ("TOPIC", Col::Initial(160.0)),
                        ("PAYLOAD", Col::Fill),
                        ("", Col::Auto(110.0)),
                    ],
                    filtered_indices.len(),
                    |i, row| {
                        let ev = &logs[filtered_indices[i]];
                        row.col(|ui| {
                            ui_kit::text(ui, ev.sender.clone(), TextStyle::Muted);
                        });
                        row.col(|ui| {
                            if ui
                                .add(
                                    egui::Label::new(
                                        egui::RichText::new(&ev.topic).color(color::ACCENT),
                                    )
                                    .sense(egui::Sense::click())
                                    .truncate(),
                                )
                                .on_hover_text("Click to select topic")
                                .clicked()
                            {
                                *self.bus_topic_input = ev.topic.clone();
                            }
                        });
                        row.col(|ui| {
                            ui_kit::text(ui, String::from_utf8_lossy(&ev.payload), TextStyle::Mono);
                        });
                        row.col(|ui| {
                            if ui_kit::button(ui, "Use", ButtonVariant::Ghost)
                                .on_hover_text("Copy topic and payload to Publish")
                                .clicked()
                            {
                                reuse_msg = Some((
                                    ev.topic.clone(),
                                    String::from_utf8_lossy(&ev.payload).into_owned(),
                                ));
                            }
                            if ui_kit::button(ui, "Resend", ButtonVariant::Secondary)
                                .on_hover_text("Publish this message again")
                                .clicked()
                            {
                                resend_msg = Some((ev.topic.clone(), ev.payload.clone()));
                            }
                        });
                    },
                );
            },
        );

        if clear_logs {
            self.bus_logs.clear();
        }
        if let Some((topic, payload)) = reuse_msg {
            *self.bus_topic_input = topic;
            *self.bus_payload_input = payload;
        }
        if let Some((topic, payload)) = resend_msg {
            self.bus.publish(HOST_SENDER.to_string(), topic, payload);
        }
    }

    fn show_plugin_manager(&mut self, ui: &mut egui::Ui) {
        ui_kit::page_header(ui, "Plugins", "");
        ui.horizontal(|ui| {
            ui_kit::text(ui, "Folder", TextStyle::Small);
            ui_kit::text(ui, plugin_dir().to_string_lossy(), TextStyle::Mono);
        });
        ui.add_space(2.0);
        status_banner(ui, self.status_msg);

        // Available plugins
        let entries = self.available_plugins.clone();
        let mut load: Option<PluginEntry> = None;
        let mut refresh = false;
        ui_kit::card_with_actions(
            ui,
            &format!("Available ({})", entries.len()),
            |ui| {
                if ui_kit::button(ui, "Refresh", ButtonVariant::Ghost).clicked() {
                    refresh = true;
                }
            },
            |ui| {
                if entries.is_empty() {
                    ui_kit::empty_state(ui, "No plugins found. Put .dll / .so / .py files into the plugin folder.");
                    return;
                }
                ui_kit::data_table(
                    ui,
                    "available_table",
                    &[
                        ("TYPE", Col::Auto(82.0)),
                        ("NAME", Col::Initial(150.0)),
                        ("", Col::Fill),
                    ],
                    entries.len(),
                    |i, row| {
                        let e = &entries[i];
                        row.col(|ui| {
                            plugin_type_badge(ui, e.is_python);
                        });
                        row.col(|ui| {
                            ui_kit::text(ui, e.name.clone(), TextStyle::Strong)
                                .on_hover_text(e.path.to_string_lossy());
                        });
                        row.col(|ui| {
                            if self.plugin_manager.is_loaded(&e.path) {
                                ui_kit::badge(ui, "Loaded", Tone::Success);
                            } else if self.plugin_manager.is_pending(&e.path) {
                                ui_kit::badge(ui, "Starting", Tone::Warning);
                            } else if ui_kit::button(ui, "Load", ButtonVariant::Primary).clicked() {
                                load = Some(e.clone());
                            }
                        });
                    },
                );
            },
        );
        if refresh {
            tracing::info!("UI: refreshing plugin list from folder");
            *self.available_plugins = available_plugins();
            self.status_msg.clear();
        }
        if let Some(entry) = load {
            tracing::info!(plugin = %entry.name, path = %entry.path.display(), "UI: Load button clicked");
            match self.plugin_manager.load(&entry) {
                Ok(()) => *self.status_msg = format!("Starting '{}'...", entry.name),
                Err(e) => *self.status_msg = format!("Error: {e}"),
            }
        }

        ui.add_space(4.0);

        // Loaded plugins
        let loaded = self.plugin_manager.loaded.clone();
        let mut unload: Option<PathBuf> = None;
        ui_kit::card(ui, Some(&format!("Loaded ({})", loaded.len())), |ui| {
            if loaded.is_empty() {
                ui_kit::empty_state(ui, "Nothing loaded yet.");
                return;
            }
            ui_kit::data_table(
                ui,
                "loaded_table",
                &[
                    ("TYPE", Col::Auto(82.0)),
                    ("NAME", Col::Initial(150.0)),
                    ("DETAILS", Col::Initial(160.0)),
                    ("", Col::Fill),
                ],
                loaded.len(),
                |i, row| {
                    let p = &loaded[i];
                    row.col(|ui| {
                        plugin_type_badge(ui, p.is_python);
                    });
                    row.col(|ui| {
                        ui_kit::text(ui, p.name.clone(), TextStyle::Strong)
                            .on_hover_text(p.path.to_string_lossy());
                    });
                    row.col(|ui| {
                        let topics = p.topics.lock().map(|t| t.clone()).unwrap_or_default();
                        let pid = p.pid.map(|pid| format!("pid {pid}")).unwrap_or_default();
                        let details = if topics.is_empty() {
                            pid
                        } else {
                            format!("{pid}  ·  topics: {}", topics.join(", "))
                        };
                        ui_kit::text(ui, details, TextStyle::Muted);
                    });
                    row.col(|ui| {
                        if ui_kit::button(ui, "Unload", ButtonVariant::Danger).clicked() {
                            unload = Some(p.path.clone());
                        }
                    });
                },
            );
        });
        if let Some(path) = unload {
            tracing::info!(path = %path.display(), "UI: Unload button clicked");
            self.unload(&path);
        }
    }

    fn show_logs(&mut self, ui: &mut egui::Ui) {
        let debug_id = egui::Id::new("logs_show_debug");
        let filter_id = egui::Id::new("logs_filter");
        let mut show_debug = ui.ctx().data(|d| d.get_temp::<bool>(debug_id).unwrap_or(true));
        let mut filter = ui
            .ctx()
            .data(|d| d.get_temp::<String>(filter_id).unwrap_or_default());

        ui_kit::page_header(ui, "Logs", "");
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text("Filter…")
                    .margin(egui::Margin::symmetric(8.0, 5.0))
                    .desired_width(200.0),
            );
            ui.checkbox(&mut show_debug, "Debug / trace");
            if ui_kit::button(ui, "Open file", ButtonVariant::Secondary)
                .on_hover_text(self.log_path.to_string_lossy())
                .clicked()
            {
                let path = self.log_path.to_string_lossy().to_string();
                tracing::info!(path = %path, "UI: opening log file in default editor");
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &path])
                    .spawn();
            }
            if ui_kit::button(ui, "Clear view", ButtonVariant::Ghost).clicked() {
                self.log_lines.clear();
            }
        });
        ui.ctx().data_mut(|d| {
            d.insert_temp(debug_id, show_debug);
            d.insert_temp(filter_id, filter.clone());
        });
        ui.add_space(4.0);

        let needle = filter.to_lowercase();
        let visible: Vec<&String> = self
            .log_lines
            .iter()
            .filter(|l| show_debug || !(l.contains(" DEBUG ") || l.contains(" TRACE ")))
            .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
            .collect();

        egui::Frame::none()
            .fill(color::BG)
            .stroke(egui::Stroke::new(1.0_f32, color::BORDER))
            .rounding(0.0)
            .inner_margin(egui::Margin::same(8.0))
            .show(ui, |ui| {
                let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show_rows(ui, row_h, visible.len(), |ui, range| {
                        for line in &visible[range] {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(line.as_str())
                                        .monospace()
                                        .color(classify_log_line(line)),
                                )
                                .truncate(),
                            );
                        }
                    });
            });
    }

    fn show_plugin_panel(&mut self, ui: &mut egui::Ui, panel_id: &str) {
        match self.plugin_panels.get(panel_id) {
            Some(panel) => {
                let state = self.panel_states.entry(panel_id.to_string()).or_default();
                ui_kit::render_plugin_ui(ui, panel_id, &panel.root, state, self.ui_events);
            }
            None => ui_kit::empty_state(ui, "Waiting for plugin…"),
        }
    }

    fn show_webview(&mut self, ui: &mut egui::Ui, panel_id: &str) {
        // A tab restored from the saved layout before its plugin started again.
        if !self.webviews.contains_key(panel_id) {
            ui_kit::empty_state(ui, "Waiting for plugin…");
            return;
        }
        let rect = ui.available_rect_before_wrap();
        let target = [
            rect.min.x as f64 * self.pixels_per_point as f64,
            rect.min.y as f64 * self.pixels_per_point as f64,
            rect.width().max(1.0) as f64 * self.pixels_per_point as f64,
            rect.height().max(1.0) as f64 * self.pixels_per_point as f64,
        ];

        // While any mouse button is held (tab drag, node resize), the layout
        // is transient - skip; the final layout is applied after release.
        if ui.input(|i| i.pointer.any_down()) {
            return;
        }
        if self.webview_rects.get(panel_id) == Some(&target) {
            return;
        }
        let now = Instant::now();
        if let Some(last) = self.webview_bounds_last.get(panel_id) {
            if now.duration_since(*last) < Duration::from_millis(100) {
                return;
            }
        }
        if let Some(wv) = self.webviews.get_mut(panel_id) {
            let _ = wv.set_bounds(WryRect {
                position: wry::dpi::PhysicalPosition::new(target[0], target[1]).into(),
                size: wry::dpi::PhysicalSize::new(target[2], target[3]).into(),
            });
            self.webview_rects.insert(panel_id.to_string(), target);
            self.webview_bounds_last.insert(panel_id.to_string(), now);
            tracing::trace!(panel_id = %panel_id, "UI: WebView2 bounds updated");
        }
    }
}

fn plugin_type_badge(ui: &mut egui::Ui, is_python: bool) {
    if is_python {
        ui_kit::type_chip(ui, "Python", color::INFO);
    } else {
        ui_kit::type_chip(ui, "Rust", color::ACCENT);
    }
}

impl eframe::App for HostApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let frame_start = Instant::now();

        // A repaint is requested every 250 ms, so consecutive update() calls
        // should never be much further apart unless the window is minimized.
        // A larger gap means the main thread was stuck OUTSIDE update():
        // painting, SwapBuffers/vsync (GPU driver), or OS message handling.
        if let Some(prev) = self.last_update_start {
            let gap_ms = frame_start.duration_since(prev).as_millis() as u64;
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
            if gap_ms > 1000 && !minimized {
                tracing::warn!(
                    gap_ms = gap_ms,
                    focused = ctx.input(|i| i.focused),
                    "Frame gap - main thread was stuck outside update() (painting / SwapBuffers / GPU driver / OS messages)"
                );
            }
        }
        self.last_update_start = Some(frame_start);

        self.drain_events(frame);
        for message in self.plugin_manager.poll() {
            self.status_msg = message;
        }

        // Status messages ("Plugin loaded", errors) fade after a few seconds
        // instead of staying on screen until the next action.
        if self.status_msg != self.status_seen {
            self.status_seen = self.status_msg.clone();
            self.status_at = frame_start;
        }
        if !self.status_msg.is_empty() && frame_start.duration_since(self.status_at) > Duration::from_secs(4) {
            self.status_msg.clear();
            self.status_seen.clear();
        }

        let has_focus = ctx.input(|i| i.focused);
        if has_focus != self.window_had_focus {
            self.window_had_focus = has_focus;
            tracing::info!(focused = has_focus, "Window focus changed");
        }

        // F1-F4 switch workspaces.
        if let Some(ws) = ctx.input(|i| self.workspaces.iter().position(|w| i.key_pressed(w.key))) {
            self.switch_workspace(ws);
        }

        self.rename_dialog(ctx);
        self.menu_bar(ctx);

        // A plugin menu entry was clicked: focus its panel if it names one,
        // and tell the plugin (it may open or refresh its window).
        if let Some(item) = self.pending_menu_click.take() {
            tracing::info!(item = %item.item_id, "UI: plugin menu item clicked");
            if let Some(panel_id) = item.panel_id.clone() {
                self.dismissed_panels.remove(&panel_id);
                if self
                    .find_tab_by(|c| matches!(c, TabContent::PluginPanel { panel_id: p } if *p == panel_id))
                    .is_some()
                {
                    self.open_or_focus(TabContent::PluginPanel { panel_id });
                }
            }
            if let Some((owner, _)) = self
                .plugin_menu_items
                .iter()
                .find(|(_, i)| i.item_id == item.item_id)
                .cloned()
            {
                let event = plugin_api::MenuEvent {
                    owner,
                    item_id: item.item_id,
                };
                if let Ok(payload) = serde_json::to_vec(&event) {
                    self.bus
                        .publish(HOST_SENDER.to_string(), plugin_api::MENU_TOPIC.to_string(), payload);
                }
            }
        }
        self.status_bar(ctx);

        let mut ui_events: Vec<UiEvent> = Vec::new();
        let pixels_per_point = ctx.pixels_per_point();
        let mut viewer = AppTabViewer {
            processes: &self.processes,
            bus: &self.bus,
            plugin_manager: &mut self.plugin_manager,
            bus_logs: &mut self.bus_logs,
            plugin_panels: &self.plugin_panels,
            panel_states: &mut self.panel_states,
            ui_events: &mut ui_events,
            webviews: &mut self.webviews,
            available_plugins: &mut self.available_plugins,
            bus_topic_input: &mut self.bus_topic_input,
            bus_payload_input: &mut self.bus_payload_input,
            bus_filter_topic: &mut self.bus_filter_topic,
            bus_filter_text: &mut self.bus_filter_text,
            status_msg: &mut self.status_msg,
            log_lines: &mut self.log_lines,
            log_path: &self.log_path,
            webview_rects: &mut self.webview_rects,
            webview_bounds_last: &mut self.webview_bounds_last,
            pixels_per_point,
        };

        DockArea::new(&mut self.workspaces[self.active_ws].dock)
            .style(self.dock_style.clone())
            .show(ctx, &mut viewer);

        self.publish_ui_events(ui_events);
        self.cleanup_closed_tabs();

        // Detect OS window move/resize: the native webview children would
        // lag behind and flicker - hide them until the window is at rest.
        let outer_pos = ctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
        let window_moving = match (outer_pos, self.last_window_pos) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        };
        self.last_window_pos = outer_pos;
        self.note_overlay_state(ctx);
        self.sync_webview_visibility(window_moving);

        let frame_ms = frame_start.elapsed().as_millis() as u64;
        let frame_no = UI_FRAME_COUNTER.fetch_add(1, Ordering::Relaxed);
        // Trace level only: the watchdog already reports real stalls, and this
        // line would otherwise flood the log at info level.
        if frame_no % 40 == 0 {
            tracing::trace!(frame = frame_no, "UI heartbeat");
        }
        if frame_ms > 150 {
            tracing::warn!(
                frame_ms = frame_ms,
                "Slow UI frame - the main thread was blocked this long"
            );
        }
        tracing::trace!(frame_ms = frame_ms, "UI frame finished");

        // Layouts are saved a few times per second at most, and only on change.
        if self.last_layout_check.elapsed() >= Duration::from_secs(2) {
            self.last_layout_check = Instant::now();
            self.save_layouts();
        }

        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_layouts();
        self.plugin_manager.shutdown_all();
    }
}

/// Maps a raw log line to a display colour based on its level marker.
fn classify_log_line(line: &str) -> egui::Color32 {
    if line.contains(" ERROR ") {
        color::ERROR
    } else if line.contains(" WARN ") {
        color::WARNING
    } else if line.contains(" DEBUG ") {
        color::INFO
    } else if line.contains(" TRACE ") {
        color::TEXT_MUTED
    } else {
        color::FG
    }
}

fn main() -> eframe::Result<()> {
    let logging = logging::init_logging();

    // Panic hook: every panic (with backtrace) also lands in the log file and
    // the Logs panel before the process dies.
    let default_panic = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("PANIC: {info}");
        tracing::error!("Backtrace:\n{}", std::backtrace::Backtrace::force_capture());
        default_panic(info);
    }));

    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        pid = std::process::id(),
        "Host starting"
    );
    tracing::info!(exe = ?std::env::current_exe(), "Host exe");
    tracing::info!(cwd = ?std::env::current_dir(), "Working directory");
    tracing::info!(log_file = %logging.log_path.display(), "Writing detailed logs here (RUST_LOG env var overrides verbosity, e.g. RUST_LOG=trace)");

    let log_path = logging.log_path.clone();
    let log_rx = logging.ui_rx.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Modular Host")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([720.0, 480.0]),
        ..Default::default()
    };
    let result = eframe::run_native(
        "Modular Host",
        options,
        Box::new(move |cc| {
            // Log which GPU / OpenGL driver the window actually runs on.
            if let Some(gl) = &cc.gl {
                use eframe::glow::HasContext;
                let (vendor, renderer, version) = unsafe {
                    (
                        gl.get_parameter_string(eframe::glow::VENDOR),
                        gl.get_parameter_string(eframe::glow::RENDERER),
                        gl.get_parameter_string(eframe::glow::VERSION),
                    )
                };
                tracing::info!(vendor = %vendor, renderer = %renderer, version = %version, "OpenGL context (GPU used by the UI)");
            } else {
                tracing::warn!("No OpenGL context available to query the GPU");
            }
            ui_kit::apply_theme(&cc.egui_ctx);
            let dock_style = ui_kit::dock_style(&cc.egui_ctx.style());
            HostApp::spawn_ui_watchdog(cc.egui_ctx.clone());
            tracing::info!("Watchdog thread started (detects OS-level main-thread stalls)");
            Ok(Box::new(HostApp::new(log_rx, log_path, dock_style)))
        }),
    );
    match &result {
        Ok(()) => tracing::info!("Host exiting normally"),
        Err(e) => tracing::error!(error = ?e, "Host exiting with error"),
    }
    // Keep the tracing file guard alive until here so the tail of the log is flushed.
    drop(logging);
    result
}
