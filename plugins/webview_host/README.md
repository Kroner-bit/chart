# webview_host

WebView2 hosting plugin for the chart host. WebView2 panels are created by
the host kernel (native child windows); this plugin is the front end that
requests them, and the template for doing so from any other plugin.

Two ways to open a WebView2 panel:

1. **Panel UI**: the plugin's own panel has a URL field; "Open" shows the
   page in a `webview_host_page` dock tab, "Close" closes it.
2. **Bus topic**: publish on `webview.open` with a JSON payload:
   ```json
   {"url": "https://example.com", "title": "Example"}
   {"html": "<h1>Hi</h1>", "title": "Note", "panel_id": "my_note"}
   ```
   `html` renders raw HTML; `panel_id` is optional (default
   `webview_host_page`), so different pages can live in different tabs.

The "Web View" entry in the Window menu focuses the plugin's panel.
