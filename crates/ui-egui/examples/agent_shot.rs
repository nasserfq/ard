//! Drives the whole عرض window offscreen (wgpu, no window) from a script, as a person would:
//! clicks, typing and keys, plus control-channel requests and screenshots. Made for testing the
//! AI Agent pane (وكيل) end to end.
//!
//! `cargo run -p deckcraft-ui-egui --example agent_shot -- script.jsonl`
//!
//! The script is JSON lines. The first line may set up the window:
//! `{"lang": "ar", "width": 1440, "height": 900, "sample": true}` (Arabic, mirrored like the app).
//! Then, one per line:
//! - `{"cmd": "slide.new", "params": {…}}` runs a command; `{"method": …, "params": …}` sends a
//!   control-channel request (printed; `UI_SHOT_FULL=1` prints whole replies).
//! - `{"click": "label"}` clicks the widget with that accessible label where it is drawn;
//!   `{"clickRole": "MultilineTextInput"}` clicks the widget with that role furthest to the (laid-out) right, the pane's.
//! - `{"type": "text"}` types into the focused widget; `{"key": "Enter"}` presses a key.
//! - `{"shot": "/abs/out.png"}`, `{"steps": n}`, `{"wait": ms}`.
//! - `{"waitAgent": ms, "transcript": "/abs/chat.json"}` runs frames until the agent's turn ends.

// A test driver for the desktop: it reads the wall clock to wait for the model.
#![allow(clippy::disallowed_methods)]

use deckcraft_engine::Session;
use deckcraft_ui_egui::{ControlRequest, Services, SlideApp};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

fn main() {
    let path = std::env::args().nth(1).expect("usage: agent_shot script.jsonl");
    let script = std::fs::read_to_string(&path).expect("read script");
    let lines: Vec<Value> = script.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).expect("json line")).collect();
    let head = lines.first().cloned().unwrap_or_default();
    let lang = head.get("lang").and_then(Value::as_str).unwrap_or("ar").to_string();
    let w = head.get("width").and_then(Value::as_f64).unwrap_or(1440.0) as f32;
    let h = head.get("height").and_then(Value::as_f64).unwrap_or(900.0) as f32;
    let mut session = if lang == "ar" { Session::arabic() } else { Session::new() };
    if head.get("sample").and_then(Value::as_bool).unwrap_or(false) {
        deckcraft_engine::sample::open_sample(&mut session).expect("sample");
    } else {
        session.execute("file.new", &Value::Null).expect("new");
    }
    let (tx, rx) = std::sync::mpsc::channel::<ControlRequest>();
    let mut app = SlideApp::new(session, Services::default());
    app.control_rx = Some(rx);
    app.ui.language = lang.clone();
    let mut harness =
        egui_kittest::Harness::builder().with_size(egui::vec2(w, h)).with_pixels_per_point(2.0).with_max_steps(64).wgpu().build_ui_state(
            |ui, app: &mut SlideApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
                deckcraft_ui_egui::mirror::output(ui.ctx());
            },
            app,
        );
    step_n(&mut harness, 14);
    for l in lines.iter().skip(if head.get("lang").is_some() || head.get("sample").is_some() || head.get("width").is_some() { 1 } else { 0 }) {
        if let Some(p) = l.get("shot").and_then(Value::as_str) {
            step_n(&mut harness, 4);
            match harness.render() {
                Ok(img) => {
                    img.save(p).expect("save png");
                    println!("shot {p}");
                }
                Err(e) => eprintln!("render failed: {e}"),
            }
        } else if let Some(n) = l.get("steps").and_then(Value::as_u64) {
            step_n(&mut harness, n as usize);
        } else if let Some(ms) = l.get("wait").and_then(Value::as_u64) {
            let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            while std::time::Instant::now() < end {
                step(&mut harness);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
        } else if let Some(ms) = l.get("waitAgent").and_then(Value::as_u64) {
            let start = std::time::Instant::now();
            let end = start + std::time::Duration::from_millis(ms);
            step_n(&mut harness, 4);
            while harness.state().agent_running() && std::time::Instant::now() < end {
                step(&mut harness);
                std::thread::sleep(std::time::Duration::from_millis(16));
            }
            step_n(&mut harness, 6);
            println!("agent: {} ms", start.elapsed().as_millis());
            if let Some(p) = l.get("transcript").and_then(Value::as_str) {
                std::fs::write(p, harness.state().agent_transcript().to_string()).expect("write transcript");
            }
        } else if let Some(label) = l.get("click").and_then(Value::as_str) {
            let rect = harness.query_by_label(label).map(|n| n.rect());
            match rect {
                Some(r) => click(&mut harness, r.center(), w),
                None => eprintln!("click: no widget labelled {label:?}"),
            }
            step_n(&mut harness, 3);
        } else if let Some(role) = l.get("clickRole").and_then(Value::as_str) {
            let role = match role {
                "MultilineTextInput" => egui::accesskit::Role::MultilineTextInput,
                "TextInput" => egui::accesskit::Role::TextInput,
                "PasswordInput" => egui::accesskit::Role::PasswordInput,
                _ => egui::accesskit::Role::Button,
            };
            // The notes box is a text input too: take the one furthest along the line (the pane's).
            let rect = harness.query_all_by_role(role).map(|n| n.rect()).max_by(|a, b| a.min.x.total_cmp(&b.min.x));
            match rect {
                Some(r) => click(&mut harness, r.center(), w),
                None => eprintln!("clickRole: none found"),
            }
            step_n(&mut harness, 3);
        } else if let Some(t) = l.get("type").and_then(Value::as_str) {
            harness.input_mut().events.push(egui::Event::Text(t.to_string()));
            step_n(&mut harness, 3);
        } else if let Some(k) = l.get("key").and_then(Value::as_str) {
            let key = egui::Key::from_name(k).expect("key name");
            for pressed in [true, false] {
                harness.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() });
                step(&mut harness);
            }
            step_n(&mut harness, 3);
        } else if let Some(id) = l.get("cmd").and_then(Value::as_str) {
            let r = harness.state_mut().run(id, l.get("params").cloned().unwrap_or(json!({})));
            println!("{id}: {}", r.map(|v| v.to_string()).unwrap_or_else(|e| format!("ERROR {e}")).chars().take(300).collect::<String>());
            step_n(&mut harness, 3);
        } else if let Some(m) = l.get("method").and_then(Value::as_str) {
            let (req, reply) = ControlRequest::new(m, l.get("params").cloned().unwrap_or_default());
            tx.send(req).expect("send");
            for _ in 0..60 {
                step(&mut harness);
                if let Ok(r) = reply.try_recv() {
                    let s = r.to_string();
                    let cut = if std::env::var_os("UI_SHOT_FULL").is_some() { s.len() } else { s.len().min(300) };
                    println!("{m}: {}", s.get(..cut).unwrap_or(&s));
                    break;
                }
            }
            step_n(&mut harness, 2);
        }
    }
}

/// A click where the person sees `at` (a point as laid out): in the mirrored Arabic window it is
/// drawn at the other side, and the app's input hook maps it back.
fn click(harness: &mut egui_kittest::Harness<'_, SlideApp>, at: egui::Pos2, width: f32) {
    let pos = if deckcraft_ui_egui::mirror::active() { egui::pos2(width - at.x, at.y) } else { at };
    harness.input_mut().events.push(egui::Event::PointerMoved(pos));
    step(harness);
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        });
        step(harness);
    }
}

fn step(harness: &mut egui_kittest::Harness<'_, SlideApp>) {
    let mut raw = std::mem::take(harness.input_mut());
    deckcraft_ui_egui::mirror::input(&mut raw);
    let ctx = harness.ctx.clone();
    harness.state_mut().raw_input_hook(&ctx, &mut raw);
    *harness.input_mut() = raw;
    harness.step();
}

fn step_n(harness: &mut egui_kittest::Harness<'_, SlideApp>, n: usize) {
    for _ in 0..n {
        step(harness);
    }
}
