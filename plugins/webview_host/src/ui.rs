//! Building the panel's declarative [`UiNode`] tree from the plugin state.

use crate::state::State;
use kroner_plugin_api::{ButtonVariant, TextStyle, UiNode};

pub const PANEL_ID: &str = "webview_host_panel";
pub const PANEL_TITLE: &str = "Web View";

/// Panel id of the WebView2 dock tab this plugin opens by default.
pub const PAGE_PANEL_ID: &str = "webview_host_page";
pub const PAGE_TITLE: &str = "Web Page";

pub const W_URL: &str = "url";
pub const W_OPEN: &str = "open";
pub const W_CLOSE: &str = "close";

/// Renders the whole panel (under the state lock).
pub fn render() {
    crate::state::with(|s| {
        let root = tree(s);
        kroner_plugin_api::support::render(PANEL_ID, PANEL_TITLE, &root);
    });
}

fn tree(s: &State) -> UiNode {
    let mut children = vec![
        UiNode::heading(PANEL_TITLE),
        UiNode::muted("Open a web page or raw HTML in a WebView2 dock panel"),
        UiNode::row(vec![
            UiNode::text_input(W_URL, s.url.clone(), "https://example.com"),
            UiNode::button(W_OPEN, "Open", ButtonVariant::Primary),
            UiNode::button(W_CLOSE, "Close page", ButtonVariant::Ghost),
        ]),
        UiNode::styled(
            "Other plugins can publish {\"url\": ...} or {\"html\": ...} on the webview.open topic.",
            TextStyle::Small,
        ),
    ];
    if !s.last_opened.is_empty() {
        children.push(UiNode::styled(s.last_opened.clone(), TextStyle::Small));
    }
    UiNode::column(children)
}
