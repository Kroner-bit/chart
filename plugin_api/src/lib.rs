use std::ffi::c_char;

pub use serde_json;

/// C-ABI compatible host API passed to native Rust plugins on initialization.
/// Each plugin receives its own instance: `host_ctx` identifies the plugin,
/// so every panel, subscription and process it creates is attributed to it.
#[repr(C)]
pub struct HostApi {
    pub host_ctx: *mut std::ffi::c_void,

    /// Publish a message to a topic on the central message bus.
    pub publish: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        sender: *const c_char,
        topic: *const c_char,
        payload: *const u8,
        payload_len: usize,
    ),

    /// Subscribe a callback to a topic on the central message bus.
    pub subscribe: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        topic: *const c_char,
        callback: extern "C" fn(
            user_data: *mut std::ffi::c_void,
            sender: *const c_char,
            topic: *const c_char,
            payload: *const u8,
            payload_len: usize,
        ),
        user_data: *mut std::ffi::c_void,
    ),

    /// Register a spawned process in the host's Process Monitor.
    pub register_process: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        pid: u32,
        name: *const c_char,
        parent_plugin: *const c_char,
    ),

    /// Unregister a process from the host's Process Monitor.
    pub unregister_process: extern "C" fn(ctx: *mut std::ffi::c_void, pid: u32),

    /// Request a WebView2 panel to be opened in the host's dock.
    pub open_webview_panel: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        panel_id: *const c_char,
        title: *const c_char,
        url_or_html: *const c_char,
        is_html: bool,
    ),

    /// Create or update a native panel built from the shared UI kit.
    /// `ui_json` is a JSON-serialized [`UiNode`] tree. User interaction is
    /// published on the bus topic returned by [`ui_event_topic`].
    pub render_panel: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        panel_id: *const c_char,
        title: *const c_char,
        ui_json: *const c_char,
    ),

    /// Close a panel (native or WebView) previously opened by this plugin.
    pub close_panel: extern "C" fn(ctx: *mut std::ffi::c_void, panel_id: *const c_char),

    /// Add an entry to the host's Window menu. On click the host focuses
    /// `panel_id` if given, and publishes a click event on [`MENU_TOPIC`].
    pub register_menu_item: extern "C" fn(
        ctx: *mut std::ffi::c_void,
        item_id: *const c_char,
        label: *const c_char,
        panel_id: *const c_char,
    ),
}

/// Entry point signature that every native Rust plugin DLL/SO must export as `plugin_init`.
pub type PluginInitFn = unsafe extern "C" fn(api: *const HostApi) -> i32;

/// Optional shutdown entry point exported as `plugin_shutdown`.
/// Called right before the plugin library is unloaded.
pub type PluginShutdownFn = unsafe extern "C" fn();

// ---------------------------------------------------------------------------
// Shared UI kit
// ---------------------------------------------------------------------------

/// Prefix of the bus topics carrying UI interaction events.
pub const UI_EVENT_TOPIC_PREFIX: &str = "ui.event.";

/// Bus topic of plugin menu clicks. Payload: `{"owner": .., "item_id": ..}`.
pub const MENU_TOPIC: &str = "ui.menu";

/// A menu entry a plugin adds to the host's Window menu.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MenuItem {
    pub item_id: String,
    pub label: String,
    /// Panel to focus when the entry is clicked (may be empty).
    #[serde(default)]
    pub panel_id: Option<String>,
}

/// Click on a plugin menu entry, published on [`MENU_TOPIC`].
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MenuEvent {
    pub owner: String,
    pub item_id: String,
}

/// Bus topic on which interaction events of `panel_id` are published.
pub fn ui_event_topic(panel_id: &str) -> String {
    format!("{UI_EVENT_TOPIC_PREFIX}{panel_id}")
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextStyle {
    #[default]
    Normal,
    Muted,
    Strong,
    Mono,
    Small,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonVariant {
    Primary,
    #[default]
    Secondary,
    Danger,
    Ghost,
}

/// Declarative UI tree. The host renders it with the same components it
/// uses for its own panels, so every window in the app looks consistent.
/// Interactive nodes carry an `id`; interactions are reported as [`UiEvent`]s.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiNode {
    /// Children stacked vertically.
    Column {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    /// Children laid out horizontally, wrapping to the next line when needed.
    Row {
        #[serde(default)]
        children: Vec<UiNode>,
    },
    /// Bordered surface with an optional title.
    Card {
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        children: Vec<UiNode>,
    },
    Heading {
        text: String,
    },
    Label {
        text: String,
        #[serde(default)]
        style: TextStyle,
    },
    Badge {
        text: String,
        #[serde(default)]
        tone: Tone,
    },
    /// Emits `click`.
    Button {
        id: String,
        text: String,
        #[serde(default)]
        variant: ButtonVariant,
    },
    /// Emits `change` (on focus loss) and `submit` (on Enter) with the text.
    TextInput {
        id: String,
        #[serde(default)]
        value: String,
        #[serde(default)]
        hint: String,
    },
    /// Emits `toggle` with a bool.
    Checkbox {
        id: String,
        label: String,
        #[serde(default)]
        checked: bool,
    },
    /// Emits `select` with the chosen option.
    Select {
        id: String,
        options: Vec<String>,
        #[serde(default)]
        selected: Option<String>,
    },
    /// Emits `change` with a number once the user releases the handle.
    Slider {
        id: String,
        min: f64,
        max: f64,
        value: f64,
    },
    /// Progress bar, `value` in 0.0..=1.0.
    Progress {
        value: f32,
        #[serde(default)]
        text: Option<String>,
    },
    /// Two-column key/value list.
    KeyValue {
        items: Vec<(String, String)>,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    /// Monospace block for logs / raw data.
    Code {
        text: String,
    },
    Separator,
    Spacer {
        #[serde(default)]
        size: Option<f32>,
    },
}

impl UiNode {
    pub fn column(children: Vec<UiNode>) -> Self {
        Self::Column { children }
    }
    pub fn row(children: Vec<UiNode>) -> Self {
        Self::Row { children }
    }
    pub fn card(title: impl Into<String>, children: Vec<UiNode>) -> Self {
        Self::Card {
            title: Some(title.into()),
            children,
        }
    }
    pub fn heading(text: impl Into<String>) -> Self {
        Self::Heading { text: text.into() }
    }
    pub fn label(text: impl Into<String>) -> Self {
        Self::Label {
            text: text.into(),
            style: TextStyle::Normal,
        }
    }
    pub fn muted(text: impl Into<String>) -> Self {
        Self::Label {
            text: text.into(),
            style: TextStyle::Muted,
        }
    }
    pub fn badge(text: impl Into<String>, tone: Tone) -> Self {
        Self::Badge {
            text: text.into(),
            tone,
        }
    }
    pub fn button(id: impl Into<String>, text: impl Into<String>, variant: ButtonVariant) -> Self {
        Self::Button {
            id: id.into(),
            text: text.into(),
            variant,
        }
    }
    pub fn text_input(id: impl Into<String>, value: impl Into<String>, hint: impl Into<String>) -> Self {
        Self::TextInput {
            id: id.into(),
            value: value.into(),
            hint: hint.into(),
        }
    }
    pub fn key_value(items: Vec<(String, String)>) -> Self {
        Self::KeyValue { items }
    }
    pub fn code(text: impl Into<String>) -> Self {
        Self::Code { text: text.into() }
    }
}

/// User interaction with a plugin panel, published as JSON on
/// [`ui_event_topic`]`(panel_id)`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UiEvent {
    pub panel_id: String,
    pub widget_id: String,
    /// `click`, `change`, `submit`, `toggle` or `select`.
    pub kind: String,
    #[serde(default)]
    pub value: serde_json::Value,
}

// ---------------------------------------------------------------------------
// Python IPC
// ---------------------------------------------------------------------------

/// JSON-RPC / stdin-stdout message format for standalone Python plugins.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PythonIpcMessage {
    BusPublish {
        topic: String,
        payload: serde_json::Value,
    },
    BusSubscribe {
        topic: String,
    },
    BusEvent {
        sender: String,
        topic: String,
        payload: serde_json::Value,
    },
    RegisterProcess {
        pid: u32,
        name: String,
    },
    UnregisterProcess {
        pid: u32,
    },
    OpenWebview {
        panel_id: String,
        title: String,
        url_or_html: String,
        is_html: bool,
    },
    /// Create or update a native panel from a [`UiNode`] tree.
    UiRender {
        panel_id: String,
        title: String,
        root: UiNode,
    },
    /// Close a panel opened by this plugin.
    ClosePanel {
        panel_id: String,
    },
    /// Add an entry to the host's Window menu.
    MenuItem {
        item_id: String,
        label: String,
        #[serde(default)]
        panel_id: String,
    },
    /// Legacy: plain text panel (rendered as a code block).
    UiText {
        panel_id: String,
        text: String,
    },
}

// ---------------------------------------------------------------------------
// Runner protocol (host <-> plugin_runner process)
// ---------------------------------------------------------------------------

/// Encodes raw bus payload bytes for the JSON protocol.
pub fn encode_payload(bytes: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    STANDARD.encode(bytes)
}

/// Decodes a payload produced by [`encode_payload`]; invalid input gives empty bytes.
pub fn decode_payload(text: &str) -> Vec<u8> {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    STANDARD.decode(text).unwrap_or_default()
}

/// Messages between the host and a `plugin_runner` process. Each message is
/// one JSON object per line over a localhost TCP connection. A Rust plugin
/// never shares a process with the host: the runner loads the DLL and
/// forwards its C API calls as these messages.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunnerMessage {
    // host -> runner
    /// Load the plugin DLL at `path` and call its `plugin_init`.
    Load { path: String },
    /// A bus event on a topic this plugin subscribed to.
    BusEvent {
        sender: String,
        topic: String,
        payload: String,
    },
    /// Call `plugin_shutdown` and exit.
    Shutdown,

    // runner -> host
    /// Result of `plugin_init` (0 = success).
    Loaded { code: i32 },
    Publish { topic: String, payload: String },
    Subscribe { topic: String },
    RegisterProcess { pid: u32, name: String },
    UnregisterProcess { pid: u32 },
    OpenWebview {
        panel_id: String,
        title: String,
        url_or_html: String,
        is_html: bool,
    },
    RenderPanel {
        panel_id: String,
        title: String,
        root: UiNode,
    },
    ClosePanel { panel_id: String },
    MenuItem {
        item_id: String,
        label: String,
        panel_id: String,
    },
}
