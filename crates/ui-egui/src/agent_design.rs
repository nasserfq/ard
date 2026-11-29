//! وكيل's slide designs: `write_presentation` gives each slide a kind (a title slide, cards, big
//! numbers, a process, a quote…) and this module draws it with the deck's theme colours, so the
//! slides look designed and still follow a theme change. Everything is drawn with ordinary
//! commands (shapes, text boxes, icons, charts, tables), so it stays editable and undoable.
//!
//! Layouts are laid out right to left for Arabic and mirrored for left-to-right decks.

use serde_json::{Value, json};

/// Runs one command on the presentation (the window, or a bare session in tests).
pub(crate) trait Exec {
    fn exec(&mut self, command: &str, params: Value) -> Result<Value, String>;
}

const W: f64 = 960.0;
const H: f64 = 540.0;
const M: f64 = 60.0;

/// The most items one slide shows; more would not fit.
const MAX_ITEMS: usize = 4;
const MAX_STEPS: usize = 5;

/// The slide kinds, for the tool's description.
pub(crate) const KINDS: &[&str] =
    &["title", "section", "bullets", "cards", "stats", "process", "features", "compare", "quote", "chart", "table", "closing", "plain"];

/// Whether `text` is written right to left.
pub(crate) fn is_rtl(text: &str) -> bool {
    text.chars().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

struct Painter<'a> {
    x: &'a mut dyn Exec,
    rtl: bool,
}

/// One item of a cards, stats, process or features slide.
struct Item {
    heading: String,
    text: String,
    icon: String,
    value: String,
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_string()
}

fn items(slide: &Value, max: usize) -> Vec<Item> {
    // Models sometimes name the list after the kind.
    ["items", "compare", "columns", "cards", "stats", "steps", "features", "points"]
        .iter()
        .find_map(|k| slide.get(*k).and_then(Value::as_array).filter(|v| !v.is_empty()))
        .map(|v| {
            v.iter()
                .take(max)
                .map(|i| match i {
                    Value::String(t) => Item { heading: t.clone(), text: String::new(), icon: String::new(), value: String::new() },
                    _ => Item { heading: s(i, "heading"), text: s(i, "text"), icon: s(i, "icon"), value: s(i, "value") },
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The icons `insert.icon` knows; anything else gets a fitting default.
fn icon_name(name: &str, fallback: &'static str) -> String {
    const KNOWN: &[&str] = &[
        "arrow-up",
        "arrow-down",
        "arrow-left",
        "arrow-right",
        "chevron-right",
        "undo-2",
        "refresh-cw",
        "move",
        "check",
        "x",
        "plus",
        "minus",
        "star",
        "heart",
        "flag",
        "bookmark",
        "award",
        "thumbs-up",
        "circle-check",
        "triangle-alert",
        "user",
        "users",
        "circle-user",
        "hand",
        "calendar",
        "clock",
        "hourglass",
        "timer",
        "mail",
        "phone",
        "message-circle",
        "bell",
        "megaphone",
        "at-sign",
        "chart-column",
        "chart-bar",
        "chart-pie",
        "trending-up",
        "target",
        "lightbulb",
        "presentation",
        "file",
        "folder",
        "file-text",
        "paperclip",
        "clipboard",
        "link",
        "download",
        "share-2",
        "house",
        "map-pin",
        "globe",
        "building",
        "compass",
        "briefcase",
        "image",
        "camera",
        "play",
        "clapperboard",
        "music",
        "settings",
        "search",
        "info",
        "circle-alert",
        "lock",
        "key",
        "zap",
        "sun",
        "moon",
        "cloud",
    ];
    if KNOWN.contains(&name) {
        return name.to_string();
    }
    // Common names models reach for, mapped to the nearest icon we have.
    let near = match name {
        "laptop" | "monitor" | "computer" | "tv" | "screen" => "presentation",
        "book" | "book-open" | "graduation-cap" | "school" | "library" => "file-text",
        "dollar-sign" | "wallet" | "coins" | "banknote" | "credit-card" | "shopping-cart" | "store" => "briefcase",
        "shield" | "shield-check" => "lock",
        "rocket" | "sparkles" | "flame" | "bolt" => "zap",
        "leaf" | "tree" | "sprout" => "sun",
        "coffee" | "cup" | "utensils" => "heart",
        "map" | "navigation" => "map-pin",
        "smartphone" | "mobile" => "phone",
        "wifi" | "server" | "database" | "cpu" | "code" => "settings",
        "eye" | "scan" => "search",
        "trophy" | "medal" | "crown" => "award",
        "activity" | "bar-chart" | "line-chart" | "pie-chart" => "trending-up",
        _ => fallback,
    };
    near.to_string()
}

fn accent(i: usize) -> String {
    format!("accent{}", 1 + i % 3)
}

impl Painter<'_> {
    /// `rect` laid out for a right-to-left slide, mirrored for a left-to-right one.
    fn r(&self, x: f64, y: f64, w: f64, h: f64) -> Value {
        let x = if self.rtl { x } else { W - x - w };
        json!([x.round(), y.round(), w.round().max(1.0), h.round().max(1.0)])
    }

    fn id(v: &Value) -> Option<u64> {
        v.get("id").and_then(Value::as_u64)
    }

    /// A text box; `align` is None for the paragraph's own start side.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, rect: Value, text: &str, size: f64, color: &str, bold: bool, align: Option<&str>, anchor: &str) -> Option<u64> {
        if text.trim().is_empty() {
            return None;
        }
        let id = Self::id(&self.x.exec("insert.textBox", json!({"rect": rect, "text": text})).ok()?);
        self.style_text(size, color, bold, align, anchor);
        id
    }

    /// Formats the selected text: size, colour, weight, alignment, no margins, shrink to fit.
    fn style_text(&mut self, size: f64, color: &str, bold: bool, align: Option<&str>, anchor: &str) {
        let x = &mut *self.x;
        if !self.rtl {
            let _ = x.exec("format.rtl", json!({"on": false}));
        }
        let _ = x.exec("format.size", json!({"size": size}));
        let _ = x.exec("format.color", json!({"color": color}));
        let _ = x.exec("format.bold", json!({"on": bold}));
        if let Some(a) = align {
            let _ = x.exec("format.align", json!({"align": a}));
        }
        let _ = x.exec("format.anchor", json!({"anchor": anchor}));
        let _ = x.exec("format.margins", json!({"left": 0, "right": 0, "top": 0, "bottom": 0}));
        let _ = x.exec("format.autofit", json!({"mode": "shrink"}));
    }

    fn shape(&mut self, preset: &str, rect: Value, fill: &str, transparency: Option<f64>) -> Option<u64> {
        let id = Self::id(&self.x.exec("shape.insert", json!({"preset": preset, "rect": rect})).ok()?);
        let _ = self.x.exec("shape.fill", json!({"color": fill}));
        if let Some(t) = transparency {
            let _ = self.x.exec("shape.fill", json!({"transparency": t}));
        }
        let _ = self.x.exec("shape.line", json!({"none": true}));
        id
    }

    fn icon(&mut self, name: &str, rect: Value, color: &str) {
        if self.x.exec("insert.icon", json!({"name": name, "rect": rect})).is_ok() {
            let _ = self.x.exec("shape.line", json!({"color": color, "width": 2}));
        }
    }

    fn background(&mut self, color: &str) {
        let _ = self.x.exec("design.background", json!({"color": color}));
    }

    /// The slide's own title placeholder, moved, styled and brought to the front.
    fn title(&mut self, rect: Value, size: f64, color: &str, align: Option<&str>, anchor: &str) {
        let Ok(info) = self.x.exec("slide.inspect", json!({})) else { return };
        let id = info.get("shapes").and_then(Value::as_array).and_then(|v| {
            v.iter().find(|s| s.get("placeholder").and_then(Value::as_str).is_some_and(|p| p == "title" || p == "ctrTitle")).and_then(Self::id)
        });
        let Some(id) = id else { return };
        if self.x.exec("edit.select", json!({"ids": [id]})).is_err() {
            return;
        }
        let b = rect.as_array().cloned().unwrap_or_default();
        let n = |i: usize| b.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        let _ = self.x.exec("shape.setBounds", json!({"x": n(0), "y": n(1), "w": n(2), "h": n(3), "ids": [id]}));
        self.style_text(size, color, true, align, anchor);
        let _ = self.x.exec("arrange.bringToFront", json!({"ids": [id]}));
    }

    /// A content slide's title at the top, with a short accent rule under it.
    fn header(&mut self) {
        let r = self.r(M, 34.0, W - 2.0 * M, 62.0);
        self.title(r, 32.0, "tx2", None, "bottom");
        let r = self.r(W - M - 70.0, 112.0, 70.0, 5.0);
        self.shape("rect", r, "accent1", None);
    }

    fn lines(&mut self, rect: Value, lines: &str, size: f64, bullet: &str, color: &str, gap: f64) {
        if self.text(rect, lines, size, "tx1", false, None, "top").is_some() {
            let _ = self.x.exec("format.bullets", json!({"on": true, "char": bullet, "color": color, "size": 70}));
            let _ = self.x.exec("format.paragraph", json!({"spaceAfter": gap}));
        }
    }
}

/// Draws slide `slide` (already created with its title) as `kind`. `index` is its place in the
/// call, for numbering sections.
pub(crate) fn draw(x: &mut dyn Exec, rtl: bool, kind: &str, slide: &Value, section_no: usize) {
    let mut p = Painter { x, rtl };
    let subtitle = s(slide, "subtitle");
    let body = s(slide, "body");
    match kind {
        "title" => {
            p.background("dk2");
            let r = p.r(-160.0, 250.0, 520.0, 520.0);
            p.shape("ellipse", r, "accent1", Some(0.15));
            let r = p.r(180.0, -140.0, 300.0, 300.0);
            p.shape("ellipse", r, "accent2", Some(0.55));
            let r = p.r(M + 180.0, 140.0, W - 2.0 * M - 180.0, 150.0);
            p.title(r, 46.0, "lt1", None, "bottom");
            let r = p.r(W - M - 90.0, 314.0, 90.0, 6.0);
            p.shape("rect", r, "accent2", None);
            let r = p.r(M + 180.0, 338.0, W - 2.0 * M - 180.0, 80.0);
            p.text(r, if subtitle.is_empty() { &body } else { &subtitle }, 20.0, "lt2", false, None, "top");
        }
        "closing" => {
            p.background("dk2");
            let r = p.r(W - 360.0, 260.0, 520.0, 520.0);
            p.shape("ellipse", r, "accent1", Some(0.15));
            let r = p.r(-100.0, -120.0, 260.0, 260.0);
            p.shape("ellipse", r, "accent2", Some(0.6));
            let r = p.r(M, 150.0, W - 2.0 * M, 130.0);
            p.title(r, 44.0, "lt1", Some("center"), "bottom");
            let r = p.r(M, 300.0, W - 2.0 * M, 90.0);
            p.text(r, if subtitle.is_empty() { &body } else { &subtitle }, 20.0, "lt2", false, Some("center"), "top");
        }
        "section" => {
            p.background("accent1");
            let r = p.r(M, 120.0, W - 2.0 * M, 140.0);
            if p.text(r, &format!("{section_no:02}"), 110.0, "lt1", true, None, "bottom").is_some() {
                let _ = p.x.exec("format.textTransparency", json!({"value": 0.35}));
            }
            let r = p.r(M, 268.0, W - 2.0 * M, 90.0);
            p.title(r, 40.0, "lt1", None, "top");
            let r = p.r(M, 362.0, W - 2.0 * M, 70.0);
            p.text(r, if subtitle.is_empty() { &body } else { &subtitle }, 20.0, "lt1", false, None, "top");
        }
        "quote" => {
            p.background("lt2");
            let quote = if s(slide, "quote").is_empty() { body.clone() } else { s(slide, "quote") };
            let r = p.r(M, 78.0, W - 2.0 * M, 110.0);
            p.text(r, "”", 150.0, "accent1", true, Some("center"), "bottom");
            let r = p.r(M + 60.0, 196.0, W - 2.0 * M - 120.0, 180.0);
            p.text(r, &quote, 30.0, "tx2", true, Some("center"), "middle");
            let by = if s(slide, "by").is_empty() { subtitle } else { s(slide, "by") };
            let r = p.r(M, 388.0, W - 2.0 * M, 40.0);
            p.text(r, &by, 18.0, "accent1", false, Some("center"), "top");
            // The title stays (for the outline and the agenda) as a small caption above.
            let r = p.r(M, 50.0, W - 2.0 * M, 30.0);
            p.title(r, 16.0, "accent1", Some("center"), "top");
        }
        "cards" => {
            p.header();
            let it = items(slide, MAX_ITEMS);
            let n = it.len().max(1) as f64;
            let gap = 24.0;
            let w = (W - 2.0 * M - gap * (n - 1.0)) / n;
            for (i, item) in it.iter().enumerate() {
                let x = W - M - w - i as f64 * (w + gap);
                let r = p.r(x, 150.0, w, 330.0);
                p.shape("roundRect", r, "lt2", None);
                let r = p.r(x, 150.0, w, 6.0);
                p.shape("rect", r, &accent(i), None);
                let d = 54.0;
                let r = p.r(x + w - d - 22.0, 180.0, d, d);
                p.shape("ellipse", r, &accent(i), None);
                let r = p.r(x + w - d - 22.0 + 13.0, 193.0, 28.0, 28.0);
                p.icon(&icon_name(&item.icon, "star"), r, "lt1");
                let r = p.r(x + 22.0, 250.0, w - 44.0, 56.0);
                p.text(r, &item.heading, if n > 3.0 { 19.0 } else { 22.0 }, "tx2", true, None, "top");
                let r = p.r(x + 22.0, 310.0, w - 44.0, 160.0);
                p.text(r, &item.text, if n > 3.0 { 15.0 } else { 17.0 }, "tx1", false, None, "top");
            }
        }
        "stats" => {
            p.header();
            let it = items(slide, MAX_ITEMS);
            let n = it.len().max(1) as f64;
            let gap = 24.0;
            let w = (W - 2.0 * M - gap * (n - 1.0)) / n;
            for (i, item) in it.iter().enumerate() {
                let x = W - M - w - i as f64 * (w + gap);
                let r = p.r(x, 165.0, w, 240.0);
                p.shape("roundRect", r, "lt2", None);
                let value = if item.value.is_empty() { &item.heading } else { &item.value };
                let label = if item.value.is_empty() { &item.text } else { &item.heading };
                let r = p.r(x + 16.0, 190.0, w - 32.0, 100.0);
                p.text(r, value, if n > 3.0 { 44.0 } else { 54.0 }, &accent(i), true, Some("center"), "middle");
                let r = p.r(x + 16.0, 298.0, w - 32.0, 90.0);
                p.text(r, label, 19.0, "tx1", false, Some("center"), "top");
            }
            let r = p.r(M, 432.0, W - 2.0 * M, 60.0);
            p.text(r, if subtitle.is_empty() { &body } else { &subtitle }, 15.0, "tx2", false, None, "top");
        }
        "process" => {
            p.header();
            let it = items(slide, MAX_STEPS);
            let n = it.len().max(1) as f64;
            let w = (W - 2.0 * M) / n;
            let y = 220.0;
            if it.len() > 1 {
                let r = p.r(M + w / 2.0, y + 27.0, W - 2.0 * M - w, 4.0);
                p.shape("rect", r, "accent1", Some(0.5));
            }
            for (i, item) in it.iter().enumerate() {
                let cx = W - M - w / 2.0 - i as f64 * w;
                let d = 58.0;
                let r = p.r(cx - d / 2.0, y, d, d);
                if p.shape("ellipse", r, "accent1", None).is_some() {
                    let _ = p.x.exec("text.set", json!({"text": (i + 1).to_string()}));
                    p.style_text(24.0, "lt1", true, Some("center"), "middle");
                }
                let r = p.r(cx - w / 2.0 + 8.0, y + 80.0, w - 16.0, 40.0);
                p.text(r, &item.heading, 18.0, "tx2", true, Some("center"), "top");
                let r = p.r(cx - w / 2.0 + 8.0, y + 124.0, w - 16.0, 150.0);
                p.text(r, &item.text, 16.0, "tx1", false, Some("center"), "top");
            }
        }
        "features" => {
            p.header();
            let it = items(slide, MAX_ITEMS);
            let n = it.len().max(1) as f64;
            let (top, bottom) = (140.0, 500.0);
            let h = (bottom - top) / n;
            for (i, item) in it.iter().enumerate() {
                let y = top + i as f64 * h;
                let d = (h - 18.0).min(56.0);
                let cy = y + (h - d) / 2.0;
                let r = p.r(W - M - d, cy, d, d);
                p.shape("ellipse", r, &accent(i), None);
                let r = p.r(W - M - d * 0.75, cy + d * 0.25, d * 0.5, d * 0.5);
                p.icon(&icon_name(&item.icon, "check"), r, "lt1");
                let tw = W - 2.0 * M - d - 24.0;
                let r = p.r(M, cy - 8.0, tw, 34.0);
                p.text(r, &item.heading, 22.0, "tx2", true, None, "bottom");
                let r = p.r(M, cy + 30.0, tw, (h - 34.0).max(20.0));
                p.text(r, &item.text, 17.0, "tx1", false, None, "top");
            }
        }
        "compare" => {
            p.header();
            let it = items(slide, 2);
            let gap = 30.0;
            let w = (W - 2.0 * M - gap) / 2.0;
            for (i, item) in it.iter().enumerate() {
                let x = W - M - w - i as f64 * (w + gap);
                let r = p.r(x, 140.0, w, 52.0);
                if p.shape("rect", r, &format!("accent{}", 1 + i), None).is_some() {
                    let _ = p.x.exec("text.set", json!({"text": item.heading}));
                    p.style_text(21.0, "lt1", true, None, "middle");
                    let _ = p.x.exec("format.margins", json!({"left": 20, "right": 20}));
                }
                let n = item.text.lines().count().max(it.iter().map(|i| i.text.lines().count()).max().unwrap_or(1)) as f64;
                let h = (n * 38.0 + 50.0).clamp(150.0, 300.0);
                let r = p.r(x, 192.0, w, h);
                p.shape("rect", r, "lt2", None);
                let r = p.r(x + 20.0, 212.0, w - 40.0, h - 36.0);
                p.lines(r, &item.text, 19.0, "•", &format!("accent{}", 1 + i), 10.0);
            }
        }
        "chart" => {
            p.header();
            let mut c = slide.get("chart").cloned().unwrap_or(json!({}));
            if let Some(o) = c.as_object_mut() {
                o.insert("rect".into(), json!([M, 135.0, W - 2.0 * M, 370.0]));
                o.entry("type").or_insert(json!("column"));
            }
            let multi = c.get("series").and_then(Value::as_array).is_some_and(|v| v.len() > 1);
            if p.x.exec("insert.chart", c).is_ok() {
                let _ = p.x.exec("chart.options", json!({"title": null, "legend": if multi { json!("b") } else { Value::Null }, "dataLabels": true}));
            }
        }
        "table" => {
            p.header();
            let rows: Vec<Vec<String>> = slide
                .get("rows")
                .and_then(Value::as_array)
                .map(|r| {
                    r.iter()
                        .take(12)
                        .map(|row| {
                            row.as_array()
                                .map(|c| c.iter().take(8).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
                                .unwrap_or_default()
                        })
                        .collect()
                })
                .unwrap_or_default();
            let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
            if !rows.is_empty() && cols > 0 {
                let h = (rows.len() as f64 * 44.0).min(370.0);
                let r = p.r(M, 140.0, W - 2.0 * M, h);
                if let Ok(t) = p.x.exec("insert.table", json!({"rows": rows.len(), "cols": cols, "rect": r})) {
                    let id = Painter::id(&t);
                    for (ri, row) in rows.iter().enumerate() {
                        for (ci, cell) in row.iter().enumerate() {
                            let _ = p.x.exec("text.set", json!({"id": id, "cell": [ri, ci], "text": cell}));
                        }
                    }
                    let _ = p.x.exec("table.style", json!({"style": "medium2-accent1", "id": id}));
                }
            }
        }
        // bullets, and anything unknown
        _ => {
            p.header();
            let r = p.r(0.0, 0.0, 300.0, H);
            p.shape("rect", r, "lt2", None);
            let r = p.r(70.0, 190.0, 160.0, 160.0);
            p.shape("ellipse", r, "accent1", None);
            let r = p.r(110.0, 230.0, 80.0, 80.0);
            p.icon(&icon_name(&s(slide, "icon"), "lightbulb"), r, "lt1");
            // The panel sits under the title; keep the title on top.
            let r = p.r(360.0, 34.0, W - M - 360.0, 62.0);
            p.title(r, 32.0, "tx2", None, "bottom");
            let r = p.r(360.0, 150.0, W - M - 360.0, 340.0);
            p.lines(r, &body, 24.0, "■", "accent1", 14.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Exec for deckcraft_engine::Session {
        fn exec(&mut self, command: &str, params: Value) -> Result<Value, String> {
            self.execute(command, &params).map_err(|e| e.to_string())
        }
    }

    fn deck() -> Vec<Value> {
        let item = |h: &str, t: &str, i: &str, v: &str| json!({"heading": h, "text": t, "icon": i, "value": v});
        vec![
            json!({"kind": "title", "title": "إطلاق مقهى أصيل", "subtitle": "تجربة قهوة مختصة"}),
            json!({"kind": "section", "title": "الفكرة", "subtitle": "لماذا الآن؟"}),
            json!({"kind": "cards", "title": "ما يميزنا", "items": [item("قهوة", "محاصيل مختارة", "star", ""), item("هوية", "تصميم نجدي", "house", ""), item("مجتمع", "أمسيات", "nope", "")]}),
            json!({"kind": "stats", "title": "بالأرقام", "items": [item("نمو سنوي", "", "", "٢٤٪"), item("زائر يوميا", "", "", "٣٥٠")]}),
            json!({"kind": "process", "title": "الخطة", "items": [item("التجهيز", "الديكور", "", ""), item("الافتتاح", "حملة", "", ""), item("النمو", "فرع ثان", "", "")]}),
            json!({"kind": "features", "title": "التسويق", "items": [item("رقمي", "محتوى قصير", "megaphone", ""), item("ولاء", "بطاقة", "heart", "")]}),
            json!({"kind": "compare", "title": "الفرص والتحديات", "items": [item("الفرص", "طلب متزايد\nدعم", "", ""), item("التحديات", "إيجارات\nمنافسة", "", "")]}),
            json!({"kind": "quote", "title": "رؤيتنا", "quote": "القهوة مكان نلتقي فيه", "by": "أصيل"}),
            json!({"kind": "chart", "title": "المبيعات", "chart": {"type": "column", "categories": ["ر١", "ر٢"], "series": [{"name": "٢٠٢٧", "values": [1, 2]}]}}),
            json!({"kind": "table", "title": "التكاليف", "rows": [["البند", "التكلفة"], ["الإيجار", "١٢٠ ألف"]]}),
            json!({"kind": "bullets", "title": "الخطوات", "body": "اعتماد الموقع\nاختيار المورد", "icon": "target"}),
            json!({"kind": "closing", "title": "شكرا لكم", "subtitle": "أسئلتكم"}),
        ]
    }

    /// Every kind draws without failing, keeps the slide title, and adds shapes. Set
    /// `ARD_DESIGN_OUT=path.deckcraft` to save the deck and look at it.
    #[test]
    fn every_kind_draws_a_titled_slide() {
        let mut s = deckcraft_engine::Session::arabic();
        s.execute("file.new", &Value::Null).unwrap();
        s.execute("design.theme", &json!({"name": "Ember"})).unwrap();
        for (i, slide) in deck().iter().enumerate() {
            let title = slide["title"].as_str().unwrap();
            s.execute("slide.new", &json!({"layout": "titleOnly", "title": title})).unwrap();
            draw(&mut s, true, slide["kind"].as_str().unwrap(), slide, i);
            let info = s.execute("slide.inspect", &json!({})).unwrap();
            assert_eq!(info["title"], title, "slide {i}");
            assert!(info["shapes"].as_array().unwrap().len() > 2, "slide {i} drew nothing");
        }
        s.execute("slide.delete", &json!({"index": 0})).unwrap();
        if let Ok(path) = std::env::var("ARD_DESIGN_OUT") {
            s.execute("file.saveAs", &json!({"path": path})).unwrap();
        }
    }

    /// A left-to-right deck is laid out as the mirror image.
    #[test]
    fn left_to_right_mirrors() {
        let mut s = deckcraft_engine::Session::with_new();
        s.execute("slide.new", &json!({"layout": "titleOnly", "title": "Plan"})).unwrap();
        draw(&mut s, false, "bullets", &json!({"body": "One\nTwo"}), 0);
        let info = s.execute("slide.inspect", &json!({})).unwrap();
        // The panel (first drawn shape after the title) sits at the right.
        let panel = info["shapes"].as_array().unwrap().iter().find(|s| s["box"][2] == json!(300.0)).unwrap();
        assert_eq!(panel["box"][0], json!(660.0));
    }

    /// Junk input draws what it can and never panics.
    #[test]
    fn hostile_slides_never_panic() {
        let mut s = deckcraft_engine::Session::arabic();
        s.execute("file.new", &Value::Null).unwrap();
        for kind in KINDS {
            for junk in [json!({}), json!({"items": [1, null, {"heading": 5}], "rows": [[null], "x"], "chart": "bad"}), json!({"items": "x"})] {
                s.execute("slide.new", &json!({"layout": "titleOnly", "title": "x"})).unwrap();
                draw(&mut s, true, kind, &junk, usize::MAX);
            }
        }
    }

    #[test]
    fn rtl_detection() {
        assert!(is_rtl("خطة الإطلاق"));
        assert!(!is_rtl("Launch plan"));
    }
}
