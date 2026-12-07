//! This fork's grooves (all four rows and the sound in one keystroke) and remote control (the
//! tools the HTTP API and the MCP server run, here called on the window's side directly, and
//! one call through the real server).

use std::io::{Read, Write};
use std::sync::Arc;

use eframe::egui::{self, Event, Modifiers, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::{Cmd, MENU_H};
use orb_ui::model::Panel;
use orb_ui::settings::Settings;
use serde_json::json;

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
    _dir: tempfile::TempDir,
}

impl Harness {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, _audio) = Link::new(Arc::new(Tables::new()), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.menu = true;
        app.settings = Settings::load_from(&dir.path().join("OpenRB-338.toml"));
        let mut h = Self {
            ctx,
            app,
            t: 0.0,
            _dir: dir,
        };
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.t += 0.016;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(PANEL_W, PANEL_H + MENU_H),
            )),
            time: Some(self.t),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    fn pattern(&self, r: usize) -> Vec<u8> {
        let p = self.app.panel.rows[r].pattern;
        self.app.link.as_ref().unwrap().pattern(r, p).to_vec()
    }
}

#[test]
fn a_groove_keeps_the_four_rows_and_the_sound() {
    let mut h = Harness::new();
    h.app.command(Cmd::GenerateRows);
    h.frame(vec![]);
    let rows: Vec<Vec<u8>> = (0..4).map(|r| h.pattern(r)).collect();
    let cutoff = h.app.panel.knob("tb303_1.cutoff");
    let tempo = h.app.panel.transport.tempo;
    // Ctrl/Cmd+Shift+S
    let key = |pressed| Event::Key {
        key: egui::Key::S,
        physical_key: Some(egui::Key::S),
        pressed,
        repeat: false,
        modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
    };
    h.frame(vec![key(true)]);
    h.frame(vec![key(false)]);
    let dir = h.app.groove_folder().unwrap();
    let list = orb_ui::groove::list(&dir);
    assert_eq!(list.len(), 1, "one groove saved");
    // something else, then the groove back
    h.app.command(Cmd::GenerateRows);
    h.frame(vec![]);
    assert_ne!(h.pattern(0), rows[0]);
    h.app.command(Cmd::LoadGroove(list[0].0.clone()));
    h.frame(vec![]);
    for (r, b) in rows.iter().enumerate() {
        assert_eq!(&h.pattern(r), b, "row {r}");
    }
    assert_eq!(h.app.panel.knob("tb303_1.cutoff"), cutoff);
    assert_eq!(h.app.panel.transport.tempo, tempo);
}

/// Grooves > Delete asks first; Escape keeps the file, Enter (Delete) removes that one file.
#[test]
fn a_groove_is_deleted_only_after_its_question() {
    let mut h = Harness::new();
    h.app.command(Cmd::SaveGroove);
    h.frame(vec![]);
    let dir = h.app.groove_folder().unwrap();
    let list = orb_ui::groove::list(&dir);
    assert_eq!(list.len(), 1);
    let (path, name) = list[0].clone();
    let key = |k: egui::Key| {
        [true, false].map(|pressed| Event::Key {
            key: k,
            physical_key: Some(k),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
    };
    h.app.command(Cmd::DeleteGroove(path.clone(), name.clone()));
    h.frame(vec![]);
    assert!(h.app.confirming_groove_delete());
    h.frame(key(egui::Key::Escape).to_vec());
    assert!(!h.app.confirming_groove_delete());
    assert!(path.exists(), "Cancel keeps the file");
    h.app.command(Cmd::DeleteGroove(path.clone(), name.clone()));
    h.frame(vec![]);
    h.frame(key(egui::Key::Enter).to_vec());
    assert!(!h.app.confirming_groove_delete());
    assert!(!path.exists(), "Delete removes it");
    assert!(orb_ui::groove::list(&dir).is_empty());
    assert_eq!(
        h.app.status.as_deref(),
        Some(format!("Groove deleted: {name}").as_str())
    );
}

#[test]
fn the_remote_tools_drive_the_panel() {
    let mut h = Harness::new();
    let state = h.app.remote_call("get_state", &json!({})).unwrap();
    assert_eq!(state["rows"].as_array().unwrap().len(), 4);
    h.app
        .remote_call(
            "set_control",
            &json!({ "id": "tb303_1.cutoff", "value": 100 }),
        )
        .unwrap();
    let c = orb_ui::behavior::knob_send(h.app.panel.knob("tb303_1.cutoff"));
    assert_eq!(c, 100);
    assert!(
        h.app
            .remote_call("set_control", &json!({ "id": "nope", "value": 1 }))
            .is_err()
    );
    h.app
        .remote_call("set_tempo", &json!({ "bpm": 128 }))
        .unwrap();
    assert_eq!(h.app.panel.transport.tempo, 128_000);
    // out of range: the reply names the tempo the panel kept
    let got = h
        .app
        .remote_call("set_tempo", &json!({ "bpm": 9999 }))
        .unwrap();
    assert_eq!(
        got["tempo_bpm"].as_f64(),
        Some(h.app.panel.transport.tempo as f64 / 1000.0)
    );
    assert!(h.app.panel.transport.tempo < 9_999_000);
    h.app
        .remote_call("set_tempo", &json!({ "bpm": 128 }))
        .unwrap();
    // a pattern out and back in, then a generated one
    let got = h
        .app
        .remote_call("get_pattern", &json!({ "row": 3 }))
        .unwrap();
    let text = got["json"].as_str().unwrap().to_string();
    h.app
        .remote_call("generate", &json!({ "row": 3, "style": "house" }))
        .unwrap();
    h.frame(vec![]);
    assert_eq!(crate_style(&h.app), "house");
    h.app
        .remote_call("set_pattern", &json!({ "row": 3, "json": text }))
        .unwrap();
    h.frame(vec![]);
    let again = h
        .app
        .remote_call("get_pattern", &json!({ "row": 3 }))
        .unwrap();
    assert_eq!(again["json"].as_str().unwrap(), text);
    h.app
        .remote_call("select_pattern", &json!({ "row": 0, "pattern": "B3" }))
        .unwrap();
    h.frame(vec![]);
    assert_eq!(h.app.panel.rows[0].pattern, 10);
    assert!(h.app.remote_call("nope", &json!({})).is_err());
}

fn crate_style(app: &App) -> &'static str {
    &orb_ui::stylegen::styles()[app.gen_style].id
}

#[test]
fn the_server_runs_when_switched_on_and_takes_a_call() {
    let mut h = Harness::new();
    h.app.command(Cmd::ToggleRemote);
    h.frame(vec![]);
    let Some(port) = h.app.remote_port() else {
        return; // the app's port is taken on this machine
    };
    let token = h.app.settings.remote_token.clone();
    assert_eq!(token.len(), 32);
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "set_tempo", "arguments": { "bpm": 99 } } })
    .to_string();
    let t = std::thread::spawn(move || {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        write!(
            s,
            "POST /mcp HTTP/1.1\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    });
    // the window's frames run the call
    for _ in 0..200 {
        h.frame(vec![]);
        if t.is_finished() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let out = t.join().unwrap();
    assert!(out.starts_with("HTTP/1.1 200"), "{out}");
    assert!(out.contains("\"isError\":false"), "{out}");
    assert_eq!(h.app.panel.transport.tempo, 99_000);
    h.app.command(Cmd::ToggleRemote);
    h.frame(vec![]);
    assert_eq!(h.app.remote_port(), None, "off again");
}
