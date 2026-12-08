//! Shared UI kit: one theme and one set of components used by the host's own
//! panels AND by plugin panels (rendered from a declarative [`UiNode`] tree),
//! so every window in the app looks and behaves the same.

use egui::{
    self, Align, Color32, Label, Layout, Margin, Response, RichText, Rounding, Stroke, Ui,
};
use egui_extras::{Column, TableBuilder};
use kroner_plugin_api::{ButtonVariant, LogLine, RichRow, TextStyle, Tone, UiEvent, UiNode};
use std::collections::HashMap;
use std::hash::Hash;

pub mod bus_graph;
pub mod color {
    use egui::Color32;

    // Project palette. Every colour in the UI comes from here.
    pub const INFO: Color32 = Color32::from_rgb(0x00, 0x9D, 0xDC);
    pub const ERROR: Color32 = Color32::from_rgb(0xD7, 0x26, 0x3D);
    pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x6F, 0x00);
    pub const BORDER: Color32 = Color32::from_rgb(0xD8, 0xD8, 0xD8);
    pub const PRIMARY: Color32 = Color32::from_rgb(0x3A, 0x18, 0xA4);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x00, 0xB0, 0x50);
    pub const WARNING: Color32 = Color32::from_rgb(0xFF, 0xD6, 0x00);
    pub const SECONDARY: Color32 = Color32::from_rgb(0x00, 0x00, 0x00);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x99, 0x99, 0x99);
    pub const BACKGROUND: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
    pub const TEXT: Color32 = Color32::from_rgb(0x22, 0x22, 0x22);
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);

    // Dark-mode roles, mapped onto the same palette.
    /// App and panel background.
    pub const BG: Color32 = SECONDARY;
    pub const PANEL: Color32 = SECONDARY;
    /// Cards, bars, inactive tabs.
    pub const SURFACE_DARK: Color32 = TEXT;
    /// Primary text.
    pub const FG: Color32 = BACKGROUND;
    pub const MUTED: Color32 = TEXT_MUTED;
    /// Hairlines and frames.
    pub const LINE: Color32 = TEXT_SECONDARY;
    /// Translucent orange for hover, translucent purple for selection.
    pub const HOVER: Color32 = Color32::from_rgba_premultiplied(40, 17, 0, 40);
    pub const SELECTION: Color32 = Color32::from_rgba_premultiplied(22, 9, 62, 96);
}

use color::*;

/// Square corners everywhere: the flat, angular look.
const RADIUS: f32 = 0.0;
const ROW_HEIGHT: f32 = 26.0;

pub fn tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Neutral => MUTED,
        Tone::Accent => INFO,
        Tone::Success => SUCCESS,
        Tone::Warning => WARNING,
        Tone::Danger => ERROR,
    }
}

// ---------------------------------------------------------------------------
// Theme
// ---------------------------------------------------------------------------

fn widget_visuals(bg: Color32, stroke: Color32, fg: Color32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0_f32, stroke),
        rounding: Rounding::same(RADIUS),
        fg_stroke: Stroke::new(1.0_f32, fg),
        expansion: 0.0,
    }
}

/// Installs the app-wide theme (dark). Call once at startup.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    style.text_styles = [
        (egui::TextStyle::Heading, egui::FontId::proportional(18.0)),
        (egui::TextStyle::Body, egui::FontId::proportional(13.5)),
        (egui::TextStyle::Button, egui::FontId::proportional(13.5)),
        (egui::TextStyle::Small, egui::FontId::proportional(11.5)),
        (egui::TextStyle::Monospace, egui::FontId::monospace(12.5)),
    ]
    .into();

    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(6.0, 5.0);
    s.button_padding = egui::vec2(10.0, 4.0);
    s.interact_size = egui::vec2(36.0, ROW_HEIGHT);
    s.menu_margin = Margin::same(4.0);
    s.window_margin = Margin::same(8.0);

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE_DARK;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE_DARK;
    v.code_bg_color = BG;
    v.window_stroke = Stroke::new(1.0_f32, LINE);
    v.window_rounding = Rounding::same(RADIUS);
    v.menu_rounding = Rounding::same(RADIUS);
    v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_shadow = egui::epaint::Shadow::NONE;
    v.selection.bg_fill = SELECTION;
    v.selection.stroke = Stroke::new(1.0_f32, PRIMARY);
    v.hyperlink_color = INFO;
    v.warn_fg_color = WARNING;
    v.error_fg_color = ERROR;
    v.striped = true;
    v.slider_trailing_fill = true;
    v.override_text_color = Some(FG);
    v.widgets.noninteractive = widget_visuals(SURFACE_DARK, LINE, FG);
    v.widgets.inactive = widget_visuals(SURFACE_DARK, LINE, FG);
    v.widgets.hovered = widget_visuals(HOVER, ACCENT, FG);
    v.widgets.active = widget_visuals(ACCENT, ACCENT, SECONDARY);
    v.widgets.open = widget_visuals(HOVER, ACCENT, FG);
    style.visuals = v;

    ctx.set_style(style);
}

/// Dock (tab bar / tab body) styling matching the theme.
#[cfg(feature = "dock")]
pub fn dock_style(style: &egui::Style) -> egui_dock::Style {
    let mut d = egui_dock::Style::from_egui(style);
    d.main_surface_border_stroke = Stroke::NONE;

    d.tab_bar.bg_fill = BG;
    d.tab_bar.height = 28.0;
    d.tab_bar.hline_color = ACCENT;
    d.tab_bar.rounding = Rounding::ZERO;

    d.tab.tab_body.bg_fill = PANEL;
    d.tab.tab_body.inner_margin = Margin::same(10.0);
    d.tab.tab_body.stroke = Stroke::new(1.0_f32, LINE);
    d.tab.tab_body.rounding = Rounding::ZERO;

    let tab = |bg: Color32, text: Color32, outline: Color32| egui_dock::TabInteractionStyle {
        outline_color: outline,
        rounding: Rounding::same(RADIUS),
        bg_fill: bg,
        text_color: text,
    };
    // Active tab: solid orange header, like a terminal section label.
    d.tab.active = tab(ACCENT, SECONDARY, ACCENT);
    d.tab.focused = tab(ACCENT, SECONDARY, ACCENT);
    d.tab.hovered = tab(HOVER, FG, ACCENT);
    d.tab.inactive = tab(SURFACE_DARK, MUTED, Color32::TRANSPARENT);
    d.tab.active_with_kb_focus = tab(ACCENT, SECONDARY, INFO);
    d.tab.focused_with_kb_focus = tab(ACCENT, SECONDARY, INFO);
    d.tab.inactive_with_kb_focus = tab(SURFACE_DARK, MUTED, INFO);
    d.tab.hline_below_active_tab_name = false;
    d.tab.minimum_width = Some(80.0);

    d.separator.color_idle = LINE;
    d.separator.color_hovered = ACCENT;
    d.separator.color_dragged = ACCENT;

    d.buttons.close_tab_color = MUTED;
    d.buttons.close_tab_active_color = SECONDARY;
    d.buttons.close_tab_bg_fill = ACCENT;

    d.overlay.selection_color = SELECTION;
    d
}

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

/// Page title with an optional muted subtitle and a hairline underneath.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.add(Label::new(RichText::new(title.to_uppercase()).size(15.0).strong().color(FG)).truncate());
    if !subtitle.is_empty() {
        ui.add(Label::new(RichText::new(subtitle).small().color(MUTED)).truncate());
    }
    ui.add_space(2.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, LINE);
    ui.add_space(6.0);
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(SURFACE_DARK)
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(RADIUS)
        .inner_margin(Margin::same(10.0))
}

/// Section title: uppercase, with a short orange bar in front of it.
fn card_title(ui: &mut Ui, title: &str) {
    ui.horizontal(|ui| {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(3.0, 12.0), egui::Sense::hover());
        ui.painter().rect_filled(bar, 0.0, ACCENT);
        ui.add(Label::new(RichText::new(title.to_uppercase()).size(11.5).strong().color(FG)).truncate());
    });
}

/// Bordered surface grouping related content.
pub fn card<R>(ui: &mut Ui, title: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    card_frame()
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if let Some(title) = title {
                card_title(ui, title);
                ui.add_space(2.0);
            }
            add(ui)
        })
        .inner
}

/// Card with a title on the left and action widgets aligned right.
pub fn card_with_actions<R>(
    ui: &mut Ui,
    title: &str,
    actions: impl FnOnce(&mut Ui),
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    card_frame()
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    actions(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| card_title(ui, title));
                });
            });
            ui.add_space(2.0);
            add(ui)
        })
        .inner
}

/// Single-line text that is cut with an ellipsis instead of overflowing; the
/// full text is shown on hover.
pub fn text(ui: &mut Ui, text: impl Into<String>, style: TextStyle) -> Response {
    ui.add(Label::new(rich(text.into(), style)).truncate())
}

/// Multi-line text that wraps inside the available width.
pub fn paragraph(ui: &mut Ui, text: impl Into<String>, style: TextStyle) -> Response {
    ui.add(Label::new(rich(text.into(), style)).wrap())
}

fn rich(text: String, style: TextStyle) -> RichText {
    match style {
        TextStyle::Normal => RichText::new(text).color(FG),
        TextStyle::Muted => RichText::new(text).color(MUTED),
        TextStyle::Strong => RichText::new(text).strong().color(FG),
        TextStyle::Mono => RichText::new(text).monospace().color(FG),
        TextStyle::Small => RichText::new(text).small().color(MUTED),
    }
}

/// Solid status tag. Only the red danger tone takes white text; every other
/// tone is bright enough that black text reads clearly on it.
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let c = tone_color(tone);
    let fg = if tone == Tone::Danger { BACKGROUND } else { SECONDARY };
    egui::Frame::none()
        .fill(c)
        .rounding(RADIUS)
        .inner_margin(Margin::symmetric(6.0, 1.0))
        .show(ui, |ui| {
            ui.add(Label::new(RichText::new(text.to_uppercase()).size(10.5).strong().color(fg)).truncate())
        })
        .response
}

/// Subtle bordered type chip with a small colour indicator square.
pub fn type_chip(ui: &mut Ui, text: &str, accent: Color32) -> Response {
    egui::Frame::none()
        .fill(accent.gamma_multiply(0.14))
        .stroke(Stroke::new(1.0_f32, accent.gamma_multiply(0.65)))
        .rounding(RADIUS)
        .inner_margin(Margin::symmetric(7.0, 2.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (dot, _) = ui.allocate_exact_size(egui::vec2(5.0, 5.0), egui::Sense::hover());
                ui.painter().rect_filled(dot, 0.0, accent);
                ui.add(
                    Label::new(RichText::new(text.to_uppercase()).size(10.5).strong().color(accent))
                        .truncate(),
                );
            });
        })
        .response
}

/// Themed button. Hover/press feedback is preserved by adjusting the widget
/// visuals instead of hard-coding a fill.
pub fn button(ui: &mut Ui, text: &str, variant: ButtonVariant) -> Response {
    let (fill, stroke, fg, hover_fill, hover_stroke, press_fill) = match variant {
        ButtonVariant::Primary => (ACCENT, ACCENT, SECONDARY, WARNING, WARNING, SECONDARY),
        ButtonVariant::Secondary => (SURFACE_DARK, LINE, FG, HOVER, ACCENT, HOVER),
        ButtonVariant::Danger => (ERROR, ERROR, BACKGROUND, ERROR, FG, SECONDARY),
        ButtonVariant::Ghost => (Color32::TRANSPARENT, Color32::TRANSPARENT, MUTED, HOVER, Color32::TRANSPARENT, HOVER),
    };
    ui.scope(|ui| {
        let w = &mut ui.style_mut().visuals.widgets;
        w.inactive = widget_visuals(fill, stroke, fg);
        w.hovered = widget_visuals(hover_fill, hover_stroke, fg);
        w.active = widget_visuals(press_fill, stroke, fg);
        ui.add(egui::Button::new(text).min_size(egui::vec2(0.0, ROW_HEIGHT)))
    })
    .inner
}

/// Coloured message strip (status / error feedback).
pub fn banner(ui: &mut Ui, text: &str, tone: Tone) {
    let c = tone_color(tone);
    egui::Frame::none()
        .fill(c.gamma_multiply(0.18))
        .stroke(Stroke::new(1.0_f32, c))
        .rounding(RADIUS)
        .inner_margin(Margin::symmetric(10.0, 6.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(Label::new(RichText::new(text).color(FG)).wrap());
        });
}

/// Muted placeholder for empty lists.
pub fn empty_state(ui: &mut Ui, text: &str) {
    ui.add_space(6.0);
    ui.vertical_centered(|ui| {
        ui.add(Label::new(RichText::new(text).color(MUTED)).wrap());
    });
    ui.add_space(6.0);
}

/// Runs `add` in a cell of fixed width, left-aligned, so truncated labels
/// line up in columns.
fn fixed_cell(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(width, ROW_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            add(ui);
        },
    );
}

/// Two-column key/value list with aligned, truncating columns.
pub fn key_value(ui: &mut Ui, items: &[(String, String)]) {
    let key_w = (ui.available_width() * 0.35).clamp(80.0, 200.0);
    for (k, v) in items {
        ui.horizontal(|ui| {
            fixed_cell(ui, key_w, |ui| {
                text(ui, k.clone(), TextStyle::Muted);
            });
            text(ui, v.clone(), TextStyle::Normal);
        });
    }
}

/// Column definition for [`data_table`].
pub enum Col {
    /// Sized to content, at least the given width.
    Auto(f32),
    /// Starts at the given width, user-resizable.
    Initial(f32),
    /// Takes the remaining width.
    Fill,
}

/// Striped table with resizable, clipping columns (no text overflow).
/// `row` draws one row: it receives the row index and the table row builder.
pub fn data_table(
    ui: &mut Ui,
    id: impl Hash,
    headers: &[(&str, Col)],
    rows: usize,
    mut row: impl FnMut(usize, &mut egui_extras::TableRow<'_, '_>),
) {
    ui.push_id(id, |ui| {
        let mut tb = TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .vscroll(false)
            .cell_layout(Layout::left_to_right(Align::Center));
        for (_, col) in headers {
            tb = tb.column(match col {
                Col::Auto(w) => Column::auto().at_least(*w).clip(true),
                Col::Initial(w) => Column::initial(*w).at_least(40.0).clip(true),
                Col::Fill => Column::remainder().at_least(60.0).clip(true),
            });
        }
        tb.header(24.0, |mut h| {
            for (title, _) in headers {
                h.col(|ui| {
                    ui.add(Label::new(RichText::new(title.to_uppercase()).size(10.5).strong().color(MUTED)).truncate());
                });
            }
        })
        .body(|body| {
            body.rows(ROW_HEIGHT + 2.0, rows, |mut r| {
                let index = r.index();
                row(index, &mut r);
            });
        });
    });
}

/// Monospace block with a dark background (logs, raw data).
pub fn code_block(ui: &mut Ui, text: &str) {
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, LINE))
        .rounding(RADIUS)
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.add(Label::new(RichText::new(text).monospace().color(FG)).wrap());
        });
}

/// Log tone colours: normal lines stay bright, levels get their colour.
fn log_tone_color(tone: Tone) -> Color32 {
    match tone {
        Tone::Neutral => FG,
        Tone::Accent => INFO,
        Tone::Success => SUCCESS,
        Tone::Warning => WARNING,
        Tone::Danger => ERROR,
    }
}

/// Virtualized log view: stick-to-bottom, only visible rows are painted, so
/// large buffers stay smooth. [`UiNode::LogView`] renderer.
fn log_view(ui: &mut Ui, lines: &[LogLine]) {
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(RADIUS)
        .inner_margin(Margin::same(8.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let row_h = ui.text_style_height(&egui::TextStyle::Monospace);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .stick_to_bottom(true)
                .show_rows(ui, row_h, lines.len(), |ui, range| {
                    for line in &lines[range] {
                        ui.add(
                            Label::new(
                                RichText::new(line.text.as_str())
                                    .monospace()
                                    .color(log_tone_color(line.tone)),
                            )
                            .truncate(),
                        );
                    }
                });
        });
}

// ---------------------------------------------------------------------------
// Plugin UI renderer
// ---------------------------------------------------------------------------

/// Local widget state of one plugin panel. Each entry stores
/// (last value sent by the plugin, current local value): the local value is
/// only overwritten when the plugin sends a NEW value, and never while the
/// user is typing in that field.
#[derive(Default)]
pub struct PanelState {
    texts: HashMap<String, (String, String)>,
    checks: HashMap<String, (bool, bool)>,
    selects: HashMap<String, (Option<String>, Option<String>)>,
    sliders: HashMap<String, (f64, f64)>,
}

/// Renders a plugin's UI tree; user interactions are appended to `events`.
pub fn render_plugin_ui(
    ui: &mut Ui,
    panel_id: &str,
    root: &UiNode,
    state: &mut PanelState,
    events: &mut Vec<UiEvent>,
) {
    let mut r = Renderer {
        panel_id,
        state,
        events,
    };
    r.node(ui, root, false);
}

struct Renderer<'a> {
    panel_id: &'a str,
    state: &'a mut PanelState,
    events: &'a mut Vec<UiEvent>,
}

impl Renderer<'_> {
    fn emit(&mut self, widget_id: &str, kind: &str, value: serde_json::Value) {
        self.events.push(UiEvent {
            panel_id: self.panel_id.to_string(),
            widget_id: widget_id.to_string(),
            kind: kind.to_string(),
            value,
        });
    }

    /// Interactive table: text cells plus per-row action buttons. A click
    /// emits `click` with the action id as widget id and the row key (or row
    /// index) as value.
    fn rich_table(&mut self, ui: &mut Ui, columns: &[String], rows: &[RichRow]) {
        // Action button columns: every row must feed the same number of
        // table columns, so the header reserves the widest action count and
        // shorter rows fill the gap with empty cells.
        let max_actions = rows.iter().map(|r| r.actions.len()).max().unwrap_or(0);
        let mut headers: Vec<(&str, Col)> = columns
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let col = if i + 1 == columns.len() { Col::Fill } else { Col::Auto(60.0) };
                (c.as_str(), col)
            })
            .collect();
        for _ in 0..max_actions {
            headers.push(("", Col::Auto(90.0)));
        }
        data_table(ui, "plugin_rich_table", &headers, rows.len(), |i, row| {
            let r = &rows[i];
            for c in 0..columns.len() {
                let cell = r.cells.get(c).cloned().unwrap_or_default();
                row.col(|ui| {
                    text(ui, cell, TextStyle::Normal);
                });
            }
            for a in 0..max_actions {
                row.col(|ui| {
                    let Some(action) = r.actions.get(a) else { return };
                    if button(ui, &action.label, action.variant).clicked() {
                        let value = match &r.key {
                            Some(key) => serde_json::Value::String(key.clone()),
                            None => serde_json::json!(i),
                        };
                        self.emit(&action.id, "click", value);
                    }
                });
            }
        });
    }

    /// Stable widget id independent of the node's position in the tree, so
    /// a re-rendered tree keeps focus and widget state.
    fn widget_id(&self, kind: &str, id: &str) -> egui::Id {
        egui::Id::new(("plugin_ui", self.panel_id, kind, id))
    }

    fn children(&mut self, ui: &mut Ui, children: &[UiNode], in_row: bool) {
        for (i, child) in children.iter().enumerate() {
            ui.push_id(i, |ui| self.node(ui, child, in_row));
        }
    }

    fn node(&mut self, ui: &mut Ui, node: &UiNode, in_row: bool) {
        match node {
            UiNode::Column { children } => {
                ui.vertical(|ui| self.children(ui, children, false));
            }
            UiNode::Row { children } => {
                ui.horizontal_wrapped(|ui| self.children(ui, children, true));
            }
            UiNode::Card { title, children } => {
                card(ui, title.as_deref(), |ui| self.children(ui, children, false));
            }
            UiNode::Heading { text } => {
                ui.add(Label::new(RichText::new(text).size(16.0).strong().color(ACCENT)).wrap());
            }
            UiNode::Label { text: t, style } => {
                if in_row {
                    text(ui, t.clone(), *style);
                } else {
                    paragraph(ui, t.clone(), *style);
                }
            }
            UiNode::Badge { text, tone } => {
                badge(ui, text, *tone);
            }
            UiNode::Button { id, text, variant } => {
                if button(ui, text, *variant).clicked() {
                    self.emit(id, "click", serde_json::Value::Null);
                }
            }
            UiNode::TextInput { id, value, hint } => {
                let wid = self.widget_id("text", id);
                let focused = ui.memory(|m| m.has_focus(wid));
                let entry = self
                    .state
                    .texts
                    .entry(id.clone())
                    .or_insert_with(|| (value.clone(), value.clone()));
                if entry.0 != *value {
                    entry.0 = value.clone();
                    if !focused {
                        entry.1 = value.clone();
                    }
                }
                let width = if in_row { 220.0 } else { ui.available_width() };
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut entry.1)
                        .id(wid)
                        .hint_text(hint.as_str())
                        .margin(Margin::symmetric(8.0, 5.0))
                        .desired_width(width),
                );
                let current = entry.1.clone();
                if resp.lost_focus() {
                    if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.emit(id, "submit", serde_json::Value::String(current));
                    } else if current != *value {
                        self.emit(id, "change", serde_json::Value::String(current));
                    }
                }
            }
            UiNode::Checkbox { id, label, checked } => {
                let entry = self
                    .state
                    .checks
                    .entry(id.clone())
                    .or_insert((*checked, *checked));
                if entry.0 != *checked {
                    *entry = (*checked, *checked);
                }
                if ui.checkbox(&mut entry.1, label.as_str()).changed() {
                    let v = entry.1;
                    self.emit(id, "toggle", serde_json::Value::Bool(v));
                }
            }
            UiNode::Select {
                id,
                options,
                selected,
            } => {
                let combo_id = self.widget_id("select", id);
                let entry = self
                    .state
                    .selects
                    .entry(id.clone())
                    .or_insert_with(|| (selected.clone(), selected.clone()));
                if entry.0 != *selected {
                    *entry = (selected.clone(), selected.clone());
                }
                let mut chosen: Option<String> = None;
                let current = entry.1.clone().unwrap_or_else(|| "Select...".to_string());
                egui::ComboBox::from_id_salt(combo_id)
                    .selected_text(current)
                    .width(if in_row { 180.0 } else { ui.available_width().min(320.0) })
                    .show_ui(ui, |ui| {
                        for opt in options {
                            let is_sel = entry.1.as_deref() == Some(opt.as_str());
                            if ui.selectable_label(is_sel, opt.as_str()).clicked() && !is_sel {
                                chosen = Some(opt.clone());
                            }
                        }
                    });
                if let Some(opt) = chosen {
                    entry.1 = Some(opt.clone());
                    self.emit(id, "select", serde_json::Value::String(opt));
                }
            }
            UiNode::Slider { id, min, max, value } => {
                let entry = self.state.sliders.entry(id.clone()).or_insert((*value, *value));
                if entry.0 != *value {
                    *entry = (*value, *value);
                }
                let resp = ui.add(egui::Slider::new(&mut entry.1, *min..=*max));
                if resp.drag_stopped() || (resp.changed() && !resp.dragged()) {
                    let v = entry.1;
                    self.emit(id, "change", serde_json::json!(v));
                }
            }
            UiNode::Progress { value, text } => {
                let mut bar = egui::ProgressBar::new(value.clamp(0.0, 1.0))
                    .fill(ACCENT)
                    .rounding(RADIUS)
                    .desired_height(14.0);
                if let Some(t) = text {
                    bar = bar.text(t.as_str());
                }
                if in_row {
                    bar = bar.desired_width(180.0);
                }
                ui.add(bar);
            }
            UiNode::KeyValue { items } => key_value(ui, items),
            UiNode::Table { columns, rows } => {
                let headers: Vec<(&str, Col)> = columns
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        let col = if i + 1 == columns.len() { Col::Fill } else { Col::Auto(60.0) };
                        (c.as_str(), col)
                    })
                    .collect();
                data_table(ui, "plugin_table", &headers, rows.len(), |i, row| {
                    for c in 0..columns.len() {
                        let cell = rows[i].get(c).cloned().unwrap_or_default();
                        row.col(|ui| {
                            text(ui, cell, TextStyle::Normal);
                        });
                    }
                });
            }
            UiNode::Code { text } => code_block(ui, text),
            UiNode::RichTable { columns, rows } => {
                self.rich_table(ui, columns, rows);
            }
            UiNode::LogView { lines } => {
                log_view(ui, lines);
            }
            UiNode::BusGraph { edges, subscriptions } => {
                bus_graph::show(ui, edges, subscriptions);
            }
            UiNode::Separator => {
                ui.separator();
            }
            UiNode::Spacer { size } => {
                ui.add_space(size.unwrap_or(8.0));
            }
        }
    }
}
