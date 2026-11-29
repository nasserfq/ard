#![cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
//! What وكيل (the AI Agent pane, [`crate::agent_ui`]) may do in عرض: its tools (the MCP server's
//! own, run in this window, plus `write_presentation`), its instructions, and making a whole turn
//! one Undo step.

use serde_json::{Value, json};

#[cfg(not(target_arch = "wasm32"))]
use crate::agent_design::Exec as _;
use crate::agent_ui::{Pal, l};

pub(crate) type App = crate::SlideApp;

/// Whether the interface is Arabic.
pub(crate) fn arabic(_app: &App, _ctx: &egui::Context) -> bool {
    crate::i18n::current().code() == "ar"
}

pub(crate) fn pal(ctx: &egui::Context) -> Pal {
    let t = crate::theme::Tokens::get(ctx);
    Pal {
        text: t.text,
        text_dim: t.text_dim,
        text_disabled: t.text_faint,
        accent: t.accent,
        on_accent: t.accent_text,
        accent_text: t.accent,
        bubble: t.selected,
        panel: t.control,
        border: t.border,
    }
}

pub(crate) fn regular(size: f32) -> egui::FontId {
    crate::theme::font(size)
}

pub(crate) fn semibold(size: f32) -> egui::FontId {
    crate::theme::bold(size)
}

pub(crate) fn has_document(app: &App) -> bool {
    app.session.active().is_some()
}

/// The presentation and its undo length when a turn began.
pub(crate) type Mark = (u64, usize);

/// What the agent remembers between the tool calls of one turn.
#[derive(Default)]
pub(crate) struct Turn {}

pub(crate) fn begin_turn(app: &mut App) -> Option<Mark> {
    app.session.undo_mark()
}

/// The whole turn becomes one Undo step.
pub(crate) fn end_turn(app: &mut App, mark: Mark, label: &str) {
    app.session.squash_undo_since(mark, label);
}

/// The agent's own tool: a whole deck (or several slides) in one step.
#[cfg(not(target_arch = "wasm32"))]
const WRITE_PRESENTATION: &str = "write_presentation";

/// The MCP tools the agent gets. Opening, saving, exporting, the slide show and the window stay
/// with the person.
#[cfg(not(target_arch = "wasm32"))]
const TOOLS: &[&str] = &[
    "inspect_document",
    "inspect_slide",
    "add_slide",
    "go_to_slide",
    "set_text",
    "add_text_box",
    "add_shape",
    "insert_table",
    "insert_chart",
    "select",
    "run_command",
    "batch",
    "list_commands",
];

/// Commands the agent may not run: files, the app, the show and Undo belong to the person.
#[cfg(not(target_arch = "wasm32"))]
fn blocked(command: &str) -> bool {
    const PREFIXES: &[&str] = &["app.", "file.", "ui.", "show.", "help.", "window."];
    PREFIXES.iter().any(|p| command.starts_with(p)) || matches!(command, "edit.undo" | "edit.redo")
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn specs() -> Vec<crate::agent::types::ToolSpec> {
    let mut out: Vec<crate::agent::types::ToolSpec> = deckcraft_mcp::tool_definitions()
        .iter()
        .filter_map(|d| {
            let name = d.get("name")?.as_str()?;
            TOOLS.contains(&name).then_some(())?;
            let schema = d.get("inputSchema").cloned().unwrap_or(json!({"type": "object"}));
            let description = d.get("description")?.as_str()?.to_string();
            Some(crate::agent::types::ToolSpec { name: name.into(), description, schema })
        })
        .collect();
    out.push(crate::agent::types::ToolSpec {
        name: WRITE_PRESENTATION.into(),
        description: "Write whole designed slides in one step: a new presentation, or several slides added to this one. Each slide \
                      has a kind, and the app draws it as a finished design in the theme's colours:\n\
                      - title: the opening slide (title + subtitle) on a dark background.\n\
                      - section: a coloured divider between parts (title + subtitle), numbered automatically.\n\
                      - bullets: 3 to 5 short points in body (one per line) beside an icon panel (icon).\n\
                      - cards: 2 to 4 items side by side, each {icon, heading, text}.\n\
                      - stats: 2 to 4 big numbers, each {value (e.g. \"٤٥٪\", \"3.2M\"), heading (what it measures)}; subtitle is an optional source line.\n\
                      - process: 3 to 5 numbered steps in order, each {heading, text}.\n\
                      - features: 2 to 4 rows with an icon, each {icon, heading, text (one sentence)}.\n\
                      - compare: exactly 2 columns, each {heading, text (points, one per line)}: pros/cons, before/after, two options.\n\
                      - quote: a memorable sentence (quote) and its source (by).\n\
                      - chart: data as a real chart: chart {type: column|bar|line|pie|doughnut, categories, series: [{name, values}]}.\n\
                      - table: rows (the first row is the header), at most 6 columns.\n\
                      - closing: the last slide (title + subtitle) on a dark background.\n\
                      - plain: the theme's own layout (layout, title, body), for adding to a deck that isn't designed this way.\n\
                      Icons: star, heart, award, target, lightbulb, trending-up, chart-column, chart-pie, users, user, hand, calendar, \
                      clock, hourglass, mail, phone, message-circle, megaphone, bell, globe, map-pin, house, building, briefcase, \
                      settings, search, lock, key, zap, sun, moon, cloud, check, circle-check, flag, thumbs-up, file-text, clipboard, \
                      camera, image, music, play, presentation, compass, link, share-2. \
                      mode \"replace\" replaces every slide (a new presentation, or an empty deck); \"append\" adds the slides after the \
                      last one. theme picks the colours and fonts: DeckCraft (blue), Harbor (sea blue, teal), Ember (warm orange, \
                      brown), Meadow (greens), Nocturne (dark, violet), Paper (grey, editorial), Coral Reef (coral, teal), Slate (indigo)."
            .into(),
        schema: json!({
            "type": "object",
            "properties": {
                "slides": {"type": "array", "items": {"type": "object", "properties": {
                    "kind": {"type": "string", "enum": crate::agent_design::KINDS},
                    "title": {"type": "string"},
                    "subtitle": {"type": "string"},
                    "body": {"type": "string", "description": "bullets: one point per line"},
                    "icon": {"type": "string"},
                    "items": {"type": "array", "items": {"type": "object", "properties": {
                        "heading": {"type": "string"}, "text": {"type": "string"}, "icon": {"type": "string"}, "value": {"type": "string"}
                    }}},
                    "quote": {"type": "string"},
                    "by": {"type": "string"},
                    "chart": {"type": "object", "properties": {
                        "type": {"type": "string"},
                        "categories": {"type": "array", "items": {"type": "string"}},
                        "series": {"type": "array", "items": {"type": "object", "properties": {
                            "name": {"type": "string"}, "values": {"type": "array", "items": {"type": "number"}}
                        }}}
                    }},
                    "rows": {"type": "array", "items": {"type": "array", "items": {"type": "string"}}},
                    "layout": {"type": "string", "description": "plain only"},
                    "notes": {"type": "string", "description": "Speaker notes"}
                }, "required": ["kind", "title"]}},
                "mode": {"type": "string", "enum": ["replace", "append"]},
                "theme": {"type": "string"}
            },
            "required": ["slides"]
        }),
    });
    out
}

/// The tools' requests, answered by this window's control handler on the spot.
#[cfg(not(target_arch = "wasm32"))]
struct InWindow<'a> {
    app: &'a mut App,
    ctx: &'a egui::Context,
}

#[cfg(not(target_arch = "wasm32"))]
impl deckcraft_mcp::Backend for InWindow<'_> {
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let (req, _rx) = crate::control::ControlRequest::new(method, params);
        let revision = self.app.session.active().map(|d| d.revision);
        let out = crate::control::handle(self.app, self.ctx, &req);
        if self.app.session.active().map(|d| d.revision) != revision {
            self.app.note_application_edit(self.ctx);
        }
        match out {
            crate::control::Outcome::Done(v) => {
                if v.get("ok").and_then(Value::as_bool) == Some(true) {
                    Ok(v.get("result").cloned().unwrap_or(Value::Null))
                } else {
                    Err(v.get("error").and_then(Value::as_str).unwrap_or("failed").to_string())
                }
            }
            crate::control::Outcome::Screenshot { .. } => Err("screenshots are not available to the agent".into()),
        }
    }
    fn has_ui(&self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "the open window".into()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl crate::agent_design::Exec for InWindow<'_> {
    fn exec(&mut self, command: &str, params: Value) -> Result<Value, String> {
        deckcraft_mcp::Backend::call(self, "engine.execute", json!({"command": command, "params": params}))
    }
}

/// The most slides one write_presentation call makes.
#[cfg(not(target_arch = "wasm32"))]
const MAX_SLIDES: usize = 60;

/// `\n` written out as characters (a model escaping twice) as real line breaks, and Markdown
/// bullets and bold marks taken off (a slide's bullets are its own).
#[cfg(not(target_arch = "wasm32"))]
fn clean_lines(t: &str) -> String {
    let t = if t.contains("\\n") { t.replace("\\t", "\t").replace("\\n", "\n") } else { t.to_string() };
    t.lines()
        .map(|line| {
            let indent: String = line.chars().take_while(|c| *c == '\t').collect();
            let rest = line.trim_start_matches('\t');
            let spaces = rest.len() - rest.trim_start().len();
            let rest = rest.trim_start();
            let rest = rest.strip_prefix("- ").or_else(|| rest.strip_prefix("* ")).or_else(|| rest.strip_prefix("• ")).unwrap_or(rest);
            let indent = if indent.is_empty() && spaces >= 2 { "\t".to_string() } else { indent };
            format!("{indent}{}", rest.replace("**", ""))
        })
        .filter(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether the presentation is still empty: one slide with no text.
#[cfg(not(target_arch = "wasm32"))]
fn deck_is_empty(app: &App) -> bool {
    app.session.active().is_some_and(|d| {
        d.doc.slides.len() <= 1 && d.doc.slides.iter().all(|s| s.shapes.iter().all(|sh| sh.text.as_ref().is_none_or(|t| t.is_empty())))
    })
}

/// The slides sent without the content their kind shows, each with what it needs. The agenda
/// (a list in the first three slides with nothing in it) is filled in from the titles instead.
#[cfg(not(target_arch = "wasm32"))]
fn empty_slides(slides: &[Value]) -> Vec<String> {
    let has_list = |s: &Value| {
        ["items", "compare", "columns", "cards", "stats", "steps", "features", "points"]
            .iter()
            .any(|k| s.get(*k).and_then(Value::as_array).is_some_and(|v| !v.is_empty()))
    };
    let text = |s: &Value, k: &str| s.get(k).and_then(Value::as_str).is_some_and(|t| !t.trim().is_empty());
    slides
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let kind = s.get("kind").and_then(Value::as_str).unwrap_or("");
            let agenda = i <= 2 && matches!(kind, "features" | "bullets");
            let need = match kind {
                "cards" | "features" if !has_list(s) && !agenda => "items [{icon, heading, text}]",
                "stats" if !has_list(s) => "items [{value, heading}]",
                "process" if !has_list(s) => "items [{heading, text}] in order",
                "compare" if !has_list(s) => "items: 2 × {heading, text (one point per line)}",
                "bullets" if !text(s, "body") && !has_list(s) && !agenda => "body (one point per line)",
                "quote" if !text(s, "quote") && !text(s, "body") => "quote and by",
                "chart" if s.get("chart").and_then(|c| c.get("series")).and_then(Value::as_array).is_none_or(Vec::is_empty) => {
                    "chart {type, categories, series: [{name, values}]}"
                }
                "table" if s.get("rows").and_then(Value::as_array).is_none_or(Vec::is_empty) => "rows",
                _ => return None,
            };
            Some(format!("slide {} ({kind}) has no {need}", i + 1))
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn write_presentation(w: &mut InWindow<'_>, input: &Value) -> Result<String, String> {
    let slides = input.get("slides").and_then(Value::as_array).cloned().unwrap_or_default();
    if slides.is_empty() {
        return Err("`slides` is empty: send the slides to write".into());
    }
    if slides.len() > MAX_SLIDES {
        return Err(format!("at most {MAX_SLIDES} slides in one call; send the rest with mode \"append\""));
    }
    let empty = empty_slides(&slides);
    if !empty.is_empty() {
        return Err(format!("Nothing was written: {}. Send write_presentation again with every slide filled in.", empty.join("; ")));
    }
    let before = w.app.session.active().map(|d| d.doc.slides.len()).unwrap_or(0);
    let replace = match input.get("mode").and_then(Value::as_str) {
        Some("replace") => true,
        Some("append") => false,
        _ => deck_is_empty(w.app),
    };
    if let Some(theme) = input.get("theme").and_then(Value::as_str).filter(|t| !t.trim().is_empty()) {
        // A theme the app doesn't have is no reason to lose the slides.
        let _ = w.exec("design.theme", json!({"name": theme}));
    }
    if before > 0 {
        w.exec("slide.go", json!({"index": before - 1}))?;
    }
    let rtl = slides.iter().any(|s| s.get("title").and_then(Value::as_str).is_some_and(crate::agent_design::is_rtl));
    let mut section = 0usize;
    for (i, s) in slides.iter().enumerate() {
        let title = s.get("title").and_then(Value::as_str).map(clean_lines).unwrap_or_default();
        let body = s.get("body").and_then(Value::as_str).map(clean_lines).unwrap_or_default();
        let kind = s.get("kind").and_then(Value::as_str).filter(|k| crate::agent_design::KINDS.contains(k));
        // An older call (a layout and no kind) still gets the theme's own layouts.
        let kind = kind.unwrap_or(if s.get("layout").is_some() { "plain" } else { "bullets" });
        let mut kind_override: Option<&str> = None;
        if kind != "plain" {
            w.exec("slide.new", json!({"layout": "titleOnly", "title": title})).map_err(|e| format!("slide {}: {e}", i + 1))?;
            if kind == "section" {
                section = section.saturating_add(1);
            }
            let mut s = s.clone();
            if let Some(o) = s.as_object_mut() {
                o.insert("body".into(), Value::String(body.clone()));
                // A list slide sent with nothing on it is the agenda: the titles of the slides after it.
                let listed = ["items", "compare", "columns", "cards", "stats", "steps", "features", "points"]
                    .iter()
                    .any(|k| o.get(*k).and_then(Value::as_array).is_some_and(|v| !v.is_empty()));
                if !listed && body.is_empty() && i <= 2 && matches!(kind, "features" | "bullets") {
                    let agenda: Vec<String> = slides
                        .iter()
                        .skip(i + 1)
                        .filter(|n| !matches!(n.get("kind").and_then(Value::as_str), Some("closing" | "section" | "quote")))
                        .filter_map(|n| n.get("title").and_then(Value::as_str).map(clean_lines))
                        .take(6)
                        .collect();
                    if kind == "features" && agenda.len() <= 4 {
                        o.insert("items".into(), json!(agenda.iter().map(|t| json!({"heading": t, "icon": "check"})).collect::<Vec<_>>()));
                    } else {
                        o.insert("body".into(), Value::String(agenda.join("\n")));
                        kind_override = Some("bullets");
                    }
                }
                if let Some(items) = o.get_mut("items").and_then(Value::as_array_mut) {
                    for it in items.iter_mut().filter_map(Value::as_object_mut) {
                        for k in ["heading", "text", "value"] {
                            if let Some(t) = it.get(k).and_then(Value::as_str) {
                                let t = clean_lines(t);
                                it.insert(k.into(), Value::String(t));
                            }
                        }
                    }
                }
            }
            crate::agent_design::draw(w, rtl, kind_override.unwrap_or(kind), &s, section);
        } else {
            let layout = s.get("layout").and_then(Value::as_str).filter(|l| !l.is_empty()).map(str::to_string).unwrap_or_else(|| {
                if i == 0 && replace {
                    "title".into()
                } else if body.is_empty() {
                    "titleOnly".into()
                } else {
                    "titleAndContent".into()
                }
            });
            let mut p = json!({"layout": layout, "title": title});
            if !body.is_empty() {
                p["body"] = json!(body);
            }
            if let Err(e) = w.exec("slide.new", p.clone()) {
                // An unknown layout name: fall back to the usual one rather than stop half way.
                p["layout"] = json!(if body.is_empty() { "titleOnly" } else { "titleAndContent" });
                w.exec("slide.new", p).map_err(|e2| format!("slide {}: {e} ({e2})", i + 1))?;
            }
        }
        if let Some(n) = s.get("notes").and_then(Value::as_str).map(clean_lines).filter(|n| !n.is_empty()) {
            w.exec("slide.notes", json!({"text": n}))?;
        }
    }
    if replace {
        for _ in 0..before {
            w.exec("slide.delete", json!({"index": 0}))?;
        }
        w.exec("slide.go", json!({"index": 0}))?;
    } else {
        w.exec("slide.go", json!({"index": before}))?;
    }
    Ok(if replace {
        format!("Wrote the presentation: {} slides.", slides.len())
    } else {
        format!("Added {} slides after slide {before}.", slides.len())
    })
}

/// Run tool `name` in this window.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn call_tool(app: &mut App, ctx: &egui::Context, _turn: &mut Turn, name: &str, input: &Value) -> Result<String, String> {
    if name != WRITE_PRESENTATION && !TOOLS.contains(&name) {
        return Err(format!("unknown tool `{name}`"));
    }
    if !has_document(app) {
        return Err("no presentation is open".into());
    }
    let commands: Vec<&str> = match name {
        "run_command" => input.get("command").and_then(Value::as_str).into_iter().collect(),
        "batch" => input
            .get("commands")
            .and_then(Value::as_array)
            .map(|v| v.iter().filter_map(|c| c.get("command").and_then(Value::as_str)).collect())
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    if let Some(c) = commands.into_iter().find(|c| blocked(c)) {
        return Err(format!("`{c}` is for the person to run, not the agent"));
    }
    let mut w = InWindow { app, ctx };
    if name == WRITE_PRESENTATION {
        return write_presentation(&mut w, input);
    }
    let mut input = input.clone();
    // Slide text in Markdown would show its marks: take them off.
    if matches!(name, "set_text" | "add_text_box" | "add_slide")
        && let Some(o) = input.as_object_mut()
    {
        for k in ["text", "title", "body"] {
            if let Some(t) = o.get(k).and_then(Value::as_str) {
                let t = clean_lines(t);
                o.insert(k.into(), Value::String(t));
            }
        }
    }
    let r = deckcraft_mcp::call_tool(&mut w, name, &input);
    let text: Vec<&str> = r.content.iter().filter_map(|c| c.get("text").and_then(Value::as_str)).collect();
    let text = text.join("\n");
    if r.is_error { Err(text) } else { Ok(text) }
}

/// The model's instructions: who it is, what it may do, and what the person is looking at.
pub(crate) fn system_prompt(app: &App) -> String {
    let (title, count, current, empty) =
        app.session.active().map(|d| (d.title.clone(), d.doc.slides.len(), d.selection.slide + 1, deck_is_empty(app))).unwrap_or_default();
    let state = if empty {
        "The presentation is still empty (one blank title slide).".to_string()
    } else {
        format!("It has {count} slides; slide {current} is showing.")
    };
    format!(
        "You are وكيل (Wakeel), the AI agent inside عرض (Ard), an Arabic-first presentation app like PowerPoint. The person \
         is looking at the presentation \"{title}\". {state} You change it live with your tools: every change happens in \
         their window while they watch.\n\
         \n\
         Quality comes first. Make decks the way a top presentation designer and speechwriter would.\n\
         - A new presentation: call write_presentation ONCE with every slide (mode \"replace\" when the deck is empty or the \
         person wants a new one). Usually 7 to 10 slides: a title slide, an agenda, the content, and a closing slide (the key \
         takeaway or a call to action). Pick a theme whose colours fit the topic when the person doesn't name one.\n\
         - Design every slide: choose the kind that shows its content best, and vary them so no two neighbouring slides look \
         the same. Ideas that sit side by side → cards; numbers that matter → stats; steps, phases or a timeline → process; \
         benefits, features or methods → features; two sides → compare; data over time or a split → chart; detailed figures → \
         table; a strong line → quote; parts of a long talk → section. The agenda is a bullets or features slide that lists \
         the titles of the slides that follow. Use plain bullets for at most two slides. Give every item a fitting icon.\n\
         - Slides are for the audience: a short, specific title (not a sentence), item headings of two to four words and item \
         texts of one short sentence; never paragraphs. Use real, specific content (facts, numbers, steps, examples), never \
         filler, but only facts you are sure of: no invented names, programs or statistics (a stats slide needs real, widely \
         known figures, or estimates labelled as such in its subtitle). The subtitle of the title slide is the topic's angle, \
         a date or the audience; never sign the deck with your own name or invent an author. Put what the speaker says in \
         the notes: two or three natural sentences per slide.\n\
         - Write in the person's language. In Arabic, eloquent Modern Standard Arabic (no English words such as vs) with correct spelling and punctuation, \
         without diacritics. Never Markdown (no **, #, or - bullets: each line of a body is already a bullet).\n\
         - Adding to an existing deck: read it first (inspect_document, inspect_slide), match its style and its language (a request in Arabic about an English deck adds English slides, unless the person asks for Arabic), and add slides with \
         write_presentation mode \"append\" (or add_slide for one). Use the designed kinds only when the deck already uses \
         them (or is yours from this conversation); otherwise kind \"plain\" keeps the deck's own look. Never delete or rewrite the person's slides unless asked.\n\
         - Changing a slide: inspect_slide gives each shape's id and text; set_text replaces a shape's text; run_command runs \
         any command (format.bold, shape.fill, design.theme, transition.set, animation.add, table.*…; list_commands finds \
         them). insert_table and insert_chart add real tables and charts with data.\n\
         - Don't open, save, export or present: the person does that. Everything you do in one turn is one Undo step.\n\
         \n\
         When you're done, reply in the person's language in one to three short sentences: what you made or changed. \
         Only describe changes your tool calls actually made. Don't paste the slides into the chat. If the person only asks \
         a question about the deck, read it and answer without changing anything."
    )
}

/// A tool call as one short line.
pub(crate) fn step_label(app: &App, name: &str, input: &Value) -> String {
    let _ = app;
    let command = |id: &str| deckcraft_engine::find_command(id).map(|c| crate::i18n::t(c.label).replace('\n', " ")).unwrap_or_else(|| id.to_string());
    match name {
        "run_command" => command(input.get("command").and_then(Value::as_str).unwrap_or("")),
        "batch" => input
            .get("commands")
            .and_then(Value::as_array)
            .map(|v| v.iter().filter_map(|c| c.get("command").and_then(Value::as_str)).take(4).map(command).collect::<Vec<_>>().join(l("، ", ", ")))
            .unwrap_or_default(),
        "write_presentation" => {
            let n = input.get("slides").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
            format!("{} ({n})", l("كتابة الشرائح وتصميمها", "Writing and designing slides"))
        }
        "inspect_document" => l("قراءة العرض", "Reading the presentation").into(),
        "inspect_slide" => l("قراءة الشريحة", "Reading a slide").into(),
        "add_slide" => l("إضافة شريحة", "Adding a slide").into(),
        "go_to_slide" => l("الانتقال إلى شريحة", "Going to a slide").into(),
        "set_text" => l("كتابة نص", "Writing text").into(),
        "add_text_box" => l("إضافة مربع نص", "Adding a text box").into(),
        "add_shape" => l("إضافة شكل", "Adding a shape").into(),
        "insert_table" => l("إدراج جدول", "Inserting a table").into(),
        "insert_chart" => l("إدراج مخطط", "Inserting a chart").into(),
        "select" => l("تحديد", "Selecting").into(),
        "list_commands" => l("البحث عن أمر", "Looking up commands").into(),
        other => other.into(),
    }
}

pub(crate) fn welcome() -> &'static str {
    l(
        "اطلب مني ما تريد في هذا العرض، فأكتب الشرائح وأصممها وأضيف الجداول والمخططات أمامك. يمكنك التراجع عن كل ما أفعله بضغطة واحدة.",
        "Ask me for anything in this presentation and I'll write and design slides, tables and charts as you watch. One Undo takes back everything I did.",
    )
}

pub(crate) fn suggestions() -> [(&'static str, &'static str); 5] {
    [
        (l("عرض عن موضوع", "A deck on a topic"), l("أنشئ عرضًا تقديميًا من ٨ شرائح عن ", "Create an 8-slide presentation about ")),
        (l("لخّص العرض", "Summarize the deck"), l("أضف شريحة في آخر العرض تلخّص أهم نقاطه.", "Add a slide at the end that summarizes the key points.")),
        (
            l("حسّن الصياغة", "Improve the wording"),
            l("حسّن صياغة نصوص الشرائح لتكون أوضح وأقصر.", "Rewrite the slides' text so it's clearer and shorter."),
        ),
        (l("أضف ملاحظات المتحدث", "Add speaker notes"), l("اكتب ملاحظات المتحدث لكل شريحة.", "Write speaker notes for every slide.")),
        (l("غيّر التصميم", "Change the design"), l("اختر تصميمًا أجمل يناسب موضوع العرض.", "Pick a nicer design that suits the topic.")),
    ]
}

/// The pane at the window's side, while it is open.
pub(crate) fn panel(app: &mut App, ui: &mut egui::Ui) {
    if !app.agent.open {
        return;
    }
    let t = crate::theme::Tokens::get(ui.ctx());
    egui::Panel::right("agent_pane")
        .resizable(true)
        .default_size(360.0)
        .size_range(280.0..=560.0)
        .frame(egui::Frame::NONE.fill(t.card).inner_margin(egui::Margin::same(10)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::agent_ui::title()).font(crate::theme::bold(16.0)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, egui::CornerRadius::same(4), t.hover);
                    }
                    crate::icons::paint(ui.painter(), r.shrink(3.0), crate::icons::Icon::Close, t.text_dim, false);
                    if resp.on_hover_text(l("إغلاق", "Close")).clicked() {
                        app.agent.open = false;
                    }
                });
            });
            ui.add_space(6.0);
            crate::agent_ui::pane(app, ui);
        });
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A slide sent without its content is reported (so the model sends it again) instead of
    /// drawn empty; an empty agenda near the start is filled from the titles.
    #[test]
    fn empty_designed_slides_are_sent_back() {
        let slides = vec![
            json!({"kind": "title", "title": "t"}),
            json!({"kind": "features", "title": "agenda"}),
            json!({"kind": "stats", "title": "numbers", "subtitle": "x"}),
            json!({"kind": "process", "title": "steps", "items": [{"heading": "a"}]}),
            json!({"kind": "compare", "title": "c", "compare": [{"heading": "a"}, {"heading": "b"}]}),
            json!({"kind": "chart", "title": "c", "chart": {"type": "pie"}}),
            json!({"kind": "closing", "title": "bye"}),
        ];
        let empty = empty_slides(&slides);
        assert_eq!(empty.len(), 2, "{empty:?}");
        assert!(empty[0].starts_with("slide 3 (stats)"));
        assert!(empty[1].starts_with("slide 6 (chart)"));
    }

    #[test]
    fn the_agent_cannot_touch_files_or_the_window() {
        for c in ["file.save", "app.print", "app.closePresentation", "show.start", "edit.undo"] {
            assert!(blocked(c), "{c}");
        }
        for c in ["slide.new", "format.bold", "design.theme", "text.set"] {
            assert!(!blocked(c), "{c}");
        }
    }

    #[test]
    fn the_agent_sees_its_tools() {
        let names: Vec<String> = specs().into_iter().map(|s| s.name).collect();
        assert_eq!(names.len(), TOOLS.len() + 1, "{names:?}");
    }

    #[test]
    fn slide_text_loses_markdown_marks() {
        assert_eq!(clean_lines("- **أولًا** نقطة\\n  - فرعية\n\n* ثانيًا"), "أولًا نقطة\n\tفرعية\nثانيًا");
    }
}
