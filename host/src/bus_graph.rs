//! Bus Graph: who publishes to which topic, who subscribes, and how much
//! data moves along each link. Drawn with plain egui painting.
//!
//! Node order inside each column is chosen to minimise crossing links
//! (barycentre sweeps, the usual layered-graph heuristic).

use crate::kernel::bus::{BusSnapshot, EdgeView};
use crate::ui_kit::{self, color, Col};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use kroner_plugin_api::TextStyle;
use std::collections::{BTreeSet, HashMap};

const NODE_W: f32 = 168.0;
const NODE_H: f32 = 24.0;
const HEADER_H: f32 = 22.0;
const MAX_SPACING: f32 = 46.0;
const CURVE_SAMPLES: usize = 28;
/// Traffic above this rate is drawn in the accent colour.
const HEAVY_BYTES_PER_SEC: f64 = 20_000.0;
/// Barycentre sweeps. Each sweep orders all three columns once.
const SWEEPS: usize = 6;
/// Above this many links the ordering search is skipped (it is quadratic).
const MAX_LINKS_FOR_ORDERING: usize = 400;

/// Draws the bus graph and the traffic table below it.
pub fn show(ui: &mut egui::Ui, snap: &BusSnapshot) {
    let senders: BTreeSet<String> = snap.edges.iter().map(|e| e.sender.clone()).collect();
    let mut topics: BTreeSet<String> = snap.edges.iter().map(|e| e.topic.clone()).collect();
    topics.extend(snap.subscriptions.iter().map(|(_, t)| t.clone()));
    let subscribers: BTreeSet<String> = snap.subscriptions.iter().map(|(o, _)| o.clone()).collect();

    let total_msgs: f64 = snap.edges.iter().map(|e| e.msgs_per_sec).sum();
    let total_bytes: f64 = snap.edges.iter().map(|e| e.bytes_per_sec).sum();
    ui_kit::page_header(
        ui,
        "Bus Graph",
        &format!(
            "{} publishers  Â·  {} topics  Â·  {} subscribers  Â·  {:.1} msg/s  Â·  {}",
            senders.len(),
            topics.len(),
            subscribers.len(),
            total_msgs,
            fmt_rate(total_bytes),
        ),
    );

    if snap.edges.is_empty() && snap.subscriptions.is_empty() {
        ui_kit::empty_state(ui, "No bus traffic yet. Load a plugin or publish from the Message Bus panel.");
        return;
    }

    let order = order_columns(
        senders.into_iter().collect(),
        topics.into_iter().collect(),
        subscribers.into_iter().collect(),
        &snap.edges,
        &snap.subscriptions,
    );
    let (sender_names, topic_names, sub_names) = (&order.senders, &order.topics, &order.subs);

    let avail = ui.available_size();
    let graph_h = (avail.y * 0.58).clamp(200.0, 460.0);
    let (outer, _) = ui.allocate_exact_size(Vec2::new(avail.x, graph_h), Sense::hover());
    let painter = ui.painter_at(outer);
    painter.rect_filled(outer, 0.0, color::BG);
    painter.rect_stroke(outer, 0.0, Stroke::new(1.0_f32, color::LINE));

    let area = Rect::from_min_max(outer.min + Vec2::new(0.0, HEADER_H), outer.max - Vec2::new(0.0, 6.0));
    let max_nodes = sender_names.len().max(topic_names.len()).max(sub_names.len()).max(1);
    let spacing = (area.height() / max_nodes as f32).min(MAX_SPACING);

    let left_x = area.left() + 14.0;
    let mid_x = area.center().x - NODE_W / 2.0;
    let right_x = area.right() - 14.0 - NODE_W;

    let sender_pos = column(sender_names, area, spacing, left_x);
    let topic_pos = column(topic_names, area, spacing, mid_x);
    let sub_pos = column(sub_names, area, spacing, right_x);

    for (text, x) in [("PUBLISHERS", left_x), ("TOPICS", mid_x), ("SUBSCRIBERS", right_x)] {
        painter.text(
            Pos2::new(x, outer.top() + 5.0),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(10.5),
            color::MUTED,
        );
    }

    // Subscriptions first (thin, grey): topic -> subscriber.
    for (owner, topic) in &snap.subscriptions {
        if let (Some(t), Some(s)) = (topic_pos.get(topic), sub_pos.get(owner)) {
            let a = Pos2::new(t.x + NODE_W / 2.0, t.y);
            let b = Pos2::new(s.x - NODE_W / 2.0, s.y);
            painter.add(Shape::line(curve(a, b), Stroke::new(1.0_f32, color::LINE)));
        }
    }

    // Traffic: publisher -> topic, weighted by data rate.
    let mut hovered: Option<usize> = None;
    let pointer = ui.input(|i| i.pointer.hover_pos());
    for (idx, edge) in snap.edges.iter().enumerate() {
        let (Some(p), Some(t)) = (sender_pos.get(&edge.sender), topic_pos.get(&edge.topic)) else {
            continue;
        };
        let a = Pos2::new(p.x + NODE_W / 2.0, p.y);
        let b = Pos2::new(t.x - NODE_W / 2.0, t.y);
        let points = curve(a, b);
        let width = (1.0 + ((edge.bytes_per_sec + 1.0).log10() as f32) * 2.2).clamp(1.0, 10.0);
        let colour = if edge.bytes_per_sec >= HEAVY_BYTES_PER_SEC {
            color::ACCENT
        } else {
            color::INFO
        };
        painter.add(Shape::line(points.clone(), Stroke::new(width, colour)));

        // Label near the middle of the link.
        let mid = points[CURVE_SAMPLES / 2];
        painter.text(
            Pos2::new(mid.x, mid.y - 9.0),
            Align2::CENTER_BOTTOM,
            format!("{:.1} msg/s Â· {}", edge.msgs_per_sec, fmt_rate(edge.bytes_per_sec)),
            FontId::proportional(10.5),
            color::FG,
        );

        if let Some(p) = pointer {
            if distance_to_polyline(p, &points) < 7.0 {
                hovered = Some(idx);
            }
        }
    }

    draw_nodes(&painter, sender_names, &sender_pos, color::LINE, color::FG);
    draw_nodes(&painter, topic_names, &topic_pos, color::ACCENT, color::ACCENT);
    draw_nodes(&painter, sub_names, &sub_pos, color::INFO, color::FG);

    if let Some(idx) = hovered {
        tooltip(&painter, outer, pointer.unwrap_or(outer.center()), &snap.edges[idx]);
    }

    ui.add_space(8.0);
    let mut rows: Vec<&EdgeView> = snap.edges.iter().collect();
    rows.sort_by(|a, b| b.bytes_per_sec.total_cmp(&a.bytes_per_sec));
    ui_kit::card(ui, Some("Traffic per topic"), |ui| {
        if rows.is_empty() {
            ui_kit::empty_state(ui, "No messages published yet.");
            return;
        }
        ui_kit::data_table(
            ui,
            "bus_traffic",
            &[
                ("SENDER", Col::Initial(170.0)),
                ("TOPIC", Col::Initial(190.0)),
                ("MSG/S", Col::Auto(70.0)),
                ("RATE", Col::Auto(90.0)),
                ("TOTAL MSG", Col::Auto(90.0)),
                ("TOTAL DATA", Col::Fill),
            ],
            rows.len(),
            |i, row| {
                let e = rows[i];
                row.col(|ui| {
                    ui_kit::text(ui, e.sender.clone(), TextStyle::Strong);
                });
                row.col(|ui| {
                    ui_kit::text(ui, e.topic.clone(), TextStyle::Normal);
                });
                row.col(|ui| {
                    ui_kit::text(ui, format!("{:.1}", e.msgs_per_sec), TextStyle::Mono);
                });
                row.col(|ui| {
                    ui_kit::text(ui, fmt_rate(e.bytes_per_sec), TextStyle::Mono);
                });
                row.col(|ui| {
                    ui_kit::text(ui, e.messages.to_string(), TextStyle::Muted);
                });
                row.col(|ui| {
                    ui_kit::text(ui, fmt_bytes(e.bytes as f64), TextStyle::Muted);
                });
            },
        );
    });
}

/// The three columns in display order.
struct Columns {
    senders: Vec<String>,
    topics: Vec<String>,
    subs: Vec<String>,
}

/// Orders the columns so that as few links as possible cross.
///
/// Starts from alphabetical order (deterministic, so the picture does not
/// jump between frames), then repeatedly moves every column to the average
/// position of its neighbours. The ordering with the fewest crossings wins.
fn order_columns(
    senders: Vec<String>,
    topics: Vec<String>,
    subs: Vec<String>,
    edges: &[EdgeView],
    subscriptions: &[(String, String)],
) -> Columns {
    let s_index: HashMap<&str, usize> = senders.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let t_index: HashMap<&str, usize> = topics.iter().enumerate().map(|(i, t)| (t.as_str(), i)).collect();
    let u_index: HashMap<&str, usize> = subs.iter().enumerate().map(|(i, u)| (u.as_str(), i)).collect();

    // Links as index pairs: sender-topic and topic-subscriber.
    let st: Vec<(usize, usize)> = edges
        .iter()
        .filter_map(|e| Some((*s_index.get(e.sender.as_str())?, *t_index.get(e.topic.as_str())?)))
        .collect();
    let tu: Vec<(usize, usize)> = subscriptions
        .iter()
        .filter_map(|(u, t)| Some((*t_index.get(t.as_str())?, *u_index.get(u.as_str())?)))
        .collect();

    let mut best = Columns {
        senders: senders.clone(),
        topics: topics.clone(),
        subs: subs.clone(),
    };
    let ordering_enabled = st.len() + tu.len() <= MAX_LINKS_FOR_ORDERING;
    if !ordering_enabled {
        return best;
    }

    // Current order of each column, as an index list.
    let mut sord: Vec<usize> = (0..senders.len()).collect();
    let mut tord: Vec<usize> = (0..topics.len()).collect();
    let mut uord: Vec<usize> = (0..subs.len()).collect();

    let t_from_s = neighbours(&st, topics.len(), false);
    let s_from_t = neighbours(&st, senders.len(), true);
    let u_from_t = neighbours(&tu, subs.len(), false);
    let t_from_u = neighbours(&tu, topics.len(), true);

    let mut spos = positions(&sord, senders.len());
    let mut tpos = positions(&tord, topics.len());
    let mut upos = positions(&uord, subs.len());
    let mut best_cross = crossings(&st, &spos, &tpos) + crossings(&tu, &tpos, &upos);
    if best_cross == 0 {
        return best;
    }

    let mut record_if_better = |cross: usize, sord: &[usize], tord: &[usize], uord: &[usize]| -> bool {
        if cross < best_cross {
            best_cross = cross;
            best = Columns {
                senders: sord.iter().map(|&i| senders[i].clone()).collect(),
                topics: tord.iter().map(|&i| topics[i].clone()).collect(),
                subs: uord.iter().map(|&i| subs[i].clone()).collect(),
            };
        }
        best_cross == 0
    };

    for _ in 0..SWEEPS {
        // Forward sweep: senders -> topics -> subscribers.
        tord = sort_by_barycentre(&tord, &t_from_s, &spos);
        tpos = positions(&tord, topics.len());
        uord = sort_by_barycentre(&uord, &u_from_t, &tpos);
        upos = positions(&uord, subs.len());
        let cross = crossings(&st, &spos, &tpos) + crossings(&tu, &tpos, &upos);
        if record_if_better(cross, &sord, &tord, &uord) {
            break;
        }

        // Backward sweep: subscribers -> topics -> senders.
        tord = sort_by_barycentre(&tord, &t_from_u, &upos);
        tpos = positions(&tord, topics.len());
        sord = sort_by_barycentre(&sord, &s_from_t, &tpos);
        spos = positions(&sord, senders.len());
        let cross = crossings(&st, &spos, &tpos) + crossings(&tu, &tpos, &upos);
        if record_if_better(cross, &sord, &tord, &uord) {
            break;
        }
    }
    best
}

/// Position of every node: `pos[node] = index in the order`.
fn positions(order: &[usize], n: usize) -> Vec<usize> {
    let mut pos = vec![0; n];
    for (p, &node) in order.iter().enumerate() {
        pos[node] = p;
    }
    pos
}

/// For each node of one column, the nodes it links to in the other column.
/// `by_first = true` groups by `.0` (`a -> [b]`); `by_first = false` groups by `.1` (`b -> [a]`).
fn neighbours(links: &[(usize, usize)], n: usize, by_first: bool) -> Vec<Vec<usize>> {
    let mut adj = vec![Vec::new(); n];
    for &(a, b) in links {
        if by_first {
            adj[a].push(b);
        } else {
            adj[b].push(a);
        }
    }
    adj
}

/// Stable sort of `order` by the average position of each node's neighbours.
/// Nodes without neighbours keep their current place.
fn sort_by_barycentre(order: &[usize], adj: &[Vec<usize>], other_pos: &[usize]) -> Vec<usize> {
    let key = |node: usize| -> f64 {
        let ns = &adj[node];
        if ns.is_empty() {
            return -1.0;
        }
        ns.iter().map(|&n| other_pos[n] as f64).sum::<f64>() / ns.len() as f64
    };
    let mut keyed: Vec<(usize, f64)> = order.iter().map(|&n| (n, key(n))).collect();
    // Nodes without links are kept in their current slot: their key is their
    // index in `order`, so they do not drift.
    for (slot, item) in keyed.iter_mut().enumerate() {
        if item.1 < 0.0 {
            item.1 = slot as f64;
        }
    }
    keyed.sort_by(|a, b| a.1.total_cmp(&b.1));
    keyed.into_iter().map(|(n, _)| n).collect()
}

/// Number of crossing pairs between two layers of links.
fn crossings(links: &[(usize, usize)], left_pos: &[usize], right_pos: &[usize]) -> usize {
    let mut count = 0;
    for i in 0..links.len() {
        for j in (i + 1)..links.len() {
            let (a1, b1) = links[i];
            let (a2, b2) = links[j];
            let l = left_pos[a1] as isize - left_pos[a2] as isize;
            let r = right_pos[b1] as isize - right_pos[b2] as isize;
            if l * r < 0 {
                count += 1;
            }
        }
    }
    count
}

/// Node centres for one column, vertically centred in `area`.
fn column(names: &[String], area: Rect, spacing: f32, x_left: f32) -> HashMap<String, Pos2> {
    let total = spacing * names.len() as f32;
    let top = area.center().y - total / 2.0 + spacing / 2.0;
    names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let pos = Pos2::new(x_left + NODE_W / 2.0, top + spacing * i as f32);
            (name.clone(), pos)
        })
        .collect()
}

fn draw_nodes(
    painter: &egui::Painter,
    names: &[String],
    positions: &HashMap<String, Pos2>,
    border: Color32,
    text: Color32,
) {
    for name in names {
        let Some(center) = positions.get(name) else { continue };
        let rect = Rect::from_center_size(*center, Vec2::new(NODE_W, NODE_H));
        painter.rect_filled(rect, 0.0, color::SURFACE_DARK);
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, border));
        painter.text(
            Pos2::new(rect.left() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            shorten(name, 22),
            FontId::proportional(12.0),
            text,
        );
    }
}

/// Cubic curve between two points, as a polyline.
fn curve(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let mid_x = (a.x + b.x) / 2.0;
    let (c1, c2) = (Pos2::new(mid_x, a.y), Pos2::new(mid_x, b.y));
    (0..=CURVE_SAMPLES)
        .map(|i| {
            let t = i as f32 / CURVE_SAMPLES as f32;
            let u = 1.0 - t;
            let x = u * u * u * a.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * b.x;
            let y = u * u * u * a.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * b.y;
            Pos2::new(x, y)
        })
        .collect()
}

fn distance_to_polyline(p: Pos2, points: &[Pos2]) -> f32 {
    points
        .windows(2)
        .map(|w| distance_to_segment(p, w[0], w[1]))
        .fold(f32::MAX, f32::min)
}

fn distance_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_sq();
    if len_sq == 0.0 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn tooltip(painter: &egui::Painter, bounds: Rect, at: Pos2, e: &EdgeView) {
    let lines = [
        format!("{}  â†’  {}", e.sender, e.topic),
        format!("{:.1} msg/s  Â·  {}", e.msgs_per_sec, fmt_rate(e.bytes_per_sec)),
        format!("total {} msgs  Â·  {}", e.messages, fmt_bytes(e.bytes as f64)),
    ];
    let text = lines.join("\n");
    let font = FontId::proportional(11.5);
    let galley = painter.layout_no_wrap(text.clone(), font.clone(), color::FG);
    let mut rect = Rect::from_min_size(at + Vec2::new(14.0, 12.0), galley.size() + Vec2::splat(12.0));
    if rect.right() > bounds.right() {
        rect = rect.translate(Vec2::new(bounds.right() - rect.right() - 4.0, 0.0));
    }
    if rect.bottom() > bounds.bottom() {
        rect = rect.translate(Vec2::new(0.0, bounds.bottom() - rect.bottom() - 4.0));
    }
    painter.rect_filled(rect, 0.0, color::SURFACE_DARK);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0_f32, color::ACCENT));
    painter.text(rect.min + Vec2::splat(6.0), Align2::LEFT_TOP, text, font, color::FG);
}

fn shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_string()
    } else {
        let cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{cut}â€¦")
    }
}

fn fmt_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        format!("{bytes:.0} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else {
        format!("{:.2} MB", bytes / (1024.0 * 1024.0))
    }
}

fn fmt_rate(bytes_per_sec: f64) -> String {
    format!("{}/s", fmt_bytes(bytes_per_sec))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(sender: &str, topic: &str) -> EdgeView {
        EdgeView {
            sender: sender.to_string(),
            topic: topic.to_string(),
            messages: 1,
            bytes: 10,
            msgs_per_sec: 1.0,
            bytes_per_sec: 10.0,
        }
    }

    #[test]
    fn order_columns_handles_asymmetric_column_sizes() {
        // Reproduces first plugin launch: 1 sender, 2 topics, 1 subscriber (2 != 1).
        let senders = vec!["rust_plugin".to_string()];
        let topics = vec!["browser.open".to_string(), "demo.topic".to_string()];
        let subs = vec!["rust_plugin".to_string()];
        let edges = vec![edge("rust_plugin", "demo.topic")];
        let subs_links = vec![("rust_plugin".to_string(), "browser.open".to_string())];

        let cols = order_columns(senders, topics, subs, &edges, &subs_links);
        assert_eq!(cols.senders.len(), 1);
        assert_eq!(cols.topics.len(), 2);
        assert_eq!(cols.subs.len(), 1);
    }

    #[test]
    fn order_columns_eliminates_avoidable_crossings() {
        // Alphabetical order:
        // senders: [A_pub, B_pub]
        // topics:  [t1, t2]
        // subs:    [X_sub, Y_sub]
        // Edges: A_pub -> t2, B_pub -> t1
        // Subs:  X_sub <- t2, Y_sub <- t1
        // Alphabetical has crossings on both layers; reordering eliminates them.
        let senders = vec!["A_pub".to_string(), "B_pub".to_string()];
        let topics = vec!["t1".to_string(), "t2".to_string()];
        let subs = vec!["X_sub".to_string(), "Y_sub".to_string()];
        let edges = vec![edge("A_pub", "t2"), edge("B_pub", "t1")];
        let subs_links = vec![
            ("X_sub".to_string(), "t2".to_string()),
            ("Y_sub".to_string(), "t1".to_string()),
        ];

        let cols = order_columns(senders, topics, subs, &edges, &subs_links);
        let s_pos: HashMap<&str, usize> = cols.senders.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let t_pos: HashMap<&str, usize> = cols.topics.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        let u_pos: HashMap<&str, usize> = cols.subs.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();

        let st: Vec<(usize, usize)> = edges.iter().map(|e| (s_pos[e.sender.as_str()], t_pos[e.topic.as_str()])).collect();
        let tu: Vec<(usize, usize)> = subs_links.iter().map(|(u, t)| (t_pos[t.as_str()], u_pos[u.as_str()])).collect();
        let identity_s: Vec<usize> = (0..2).collect();
        let identity_t: Vec<usize> = (0..2).collect();
        let identity_u: Vec<usize> = (0..2).collect();

        assert_eq!(
            crossings(&st, &identity_s, &identity_t) + crossings(&tu, &identity_t, &identity_u),
            0
        );
    }
}
