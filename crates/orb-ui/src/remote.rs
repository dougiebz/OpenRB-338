//! Remote control (this fork's addition): an HTTP API and an MCP server, so a script or an AI
//! assistant (Claude Code's `claude mcp add`) can drive the app or a plugin's editor: play and
//! stop, the tempo, any control by name, read and write patterns, generate, grooves, Song Mode,
//! the state, and in the app load and save.
//!
//! Off by default (Options > Remote Control). It listens on this machine only (127.0.0.1): the
//! app on port [`APP_PORT`], a plugin's editor on the first free port of [`PLUGIN_PORTS`] (one
//! per instance, while its editor is open). Every request carries the token of the settings as
//! `Authorization: Bearer <token>`.
//!
//! - `POST /mcp`: MCP over Streamable HTTP, JSON-RPC 2.0 answered as JSON (`initialize`, `ping`,
//!   `tools/list`, `tools/call`; notifications get 202).
//! - `GET /api/v1/tools`: the tools; `POST /api/v1/tools/<name>` with the arguments as a JSON
//!   object: the result as JSON (400 with `{"error": ...}` when it fails).
//!
//! The server's threads only parse and answer; every tool runs on the window's thread, in the
//! next frame ([`App::remote_tick`]), so it acts as the panel does (heard, Undo, the song
//! modified).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

use crate::app::App;

/// The app's port.
pub const APP_PORT: u16 = 7338;
/// The ports a plugin's editor tries, in order.
pub const PLUGIN_PORTS: std::ops::Range<u16> = 7339..7355;
/// How long a request waits for the window to run its tool.
const WAIT: Duration = Duration::from_secs(5);
/// The largest request body taken.
const MAX_BODY: usize = 1 << 20;

/// A tool call handed to the window's thread.
pub struct Call {
    pub tool: String,
    pub args: Value,
    pub reply: mpsc::Sender<Result<Value, String>>,
}

/// A running server; dropping it stops it.
pub struct Server {
    pub port: u16,
    pub calls: mpsc::Receiver<Call>,
    stop: Arc<AtomicBool>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // wake the accept loop
        let _ = TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], self.port)),
            Duration::from_millis(200),
        );
    }
}

/// Starts a server on the first free port of `ports` on 127.0.0.1. `wake` asks the window for
/// a frame (a tool runs in it).
pub fn start(
    ports: impl IntoIterator<Item = u16>,
    token: String,
    wake: impl Fn() + Send + Sync + 'static,
) -> Result<Server, String> {
    let (listener, port) = ports
        .into_iter()
        .find_map(|p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))
        .ok_or("no free port for the remote control")?;
    let (tx, rx) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stop2 = stop.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
    std::thread::Builder::new()
        .name("orb remote".into())
        .spawn(move || {
            for stream in listener.incoming() {
                if stop2.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let (tx, token, wake) = (tx.clone(), token.clone(), wake.clone());
                let _ = std::thread::Builder::new()
                    .name("orb remote request".into())
                    .spawn(move || {
                        let _ = handle(stream, &token, &tx, &*wake);
                    });
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(Server {
        port,
        calls: rx,
        stop,
    })
}

/// A new random token (32 hex digits) from the clock and the process.
pub fn new_token() -> String {
    let mut x = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
        ^ (std::process::id() as u64).rotate_left(32);
    let mut out = String::new();
    for _ in 0..2 {
        // splitmix64
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        out.push_str(&format!("{:016x}", z ^ (z >> 31)));
    }
    out
}

/// A request: the method, the path, the bearer token, the body.
struct Request {
    method: String,
    path: String,
    bearer: Option<String>,
    body: Vec<u8>,
}

fn read_request(stream: &TcpStream) -> Result<Request, String> {
    let mut r = BufReader::new(stream);
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let (mut len, mut bearer) = (0usize, None);
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).map_err(|e| e.to_string())? == 0 {
            break;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "content-length" {
                len = v.parse().unwrap_or(0);
            } else if k == "authorization" {
                bearer = v.strip_prefix("Bearer ").map(str::to_string);
            }
        }
    }
    if len > MAX_BODY {
        return Err("request too large".into());
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).map_err(|e| e.to_string())?;
    Ok(Request {
        method,
        path,
        bearer,
        body,
    })
}

fn respond(mut s: &TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    s.flush()
}

fn handle(
    stream: TcpStream,
    token: &str,
    tx: &mpsc::Sender<Call>,
    wake: &(dyn Fn() + Send + Sync),
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    let req = match read_request(&stream) {
        Ok(r) => r,
        Err(e) => {
            return respond(
                &stream,
                "400 Bad Request",
                &json!({ "error": e }).to_string(),
            );
        }
    };
    if req.bearer.as_deref() != Some(token) {
        return respond(
            &stream,
            "401 Unauthorized",
            &json!({ "error": "a valid token is needed (Authorization: Bearer ...)" }).to_string(),
        );
    }
    let call = |tool: &str, args: Value| -> Result<Value, String> {
        let (rtx, rrx) = mpsc::channel();
        tx.send(Call {
            tool: tool.into(),
            args,
            reply: rtx,
        })
        .map_err(|_| "the window is closed".to_string())?;
        wake();
        rrx.recv_timeout(WAIT)
            .map_err(|_| "the window did not answer in time".to_string())?
    };
    let body: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
    match (req.method.as_str(), req.path.as_str()) {
        ("POST", "/mcp") => match mcp(&body, &call) {
            Some(v) => respond(&stream, "200 OK", &v.to_string()),
            None => respond(&stream, "202 Accepted", ""),
        },
        ("GET", "/api/v1/tools") => {
            respond(&stream, "200 OK", &json!({ "tools": tools() }).to_string())
        }
        ("POST", p) if p.starts_with("/api/v1/tools/") => {
            let name = &p["/api/v1/tools/".len()..];
            let args = if body.is_null() { json!({}) } else { body };
            match call(name, args) {
                Ok(v) => respond(&stream, "200 OK", &v.to_string()),
                Err(e) => respond(
                    &stream,
                    "400 Bad Request",
                    &json!({ "error": e }).to_string(),
                ),
            }
        }
        _ => respond(
            &stream,
            "404 Not Found",
            &json!({ "error": "not found" }).to_string(),
        ),
    }
}

/// One JSON-RPC message of MCP; `None` for a notification (no answer).
pub fn mcp(msg: &Value, call: &dyn Fn(&str, Value) -> Result<Value, String>) -> Option<Value> {
    let id = msg.get("id").cloned()?;
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": params.get("protocolVersion").cloned()
                .unwrap_or_else(|| json!("2025-06-18")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "openrb-338", "version": crate::about::VERSION },
            "instructions": "Drives Reboot Groovebox (two TB-303s, a TR-808, a TR-909): get_state first; \
                patterns are rows 0 303-1, 1 303-2, 2 808, 3 909; values are 0..127.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            match call(name, args) {
                Ok(v) => json!({
                    "content": [{ "type": "text", "text": v.to_string() }],
                    "structuredContent": v,
                    "isError": false,
                }),
                Err(e) => json!({
                    "content": [{ "type": "text", "text": e }],
                    "isError": true,
                }),
            }
        }
        _ => {
            return Some(json!({
                "jsonrpc": "2.0", "id": id,
                "error": { "code": -32601, "message": format!("unknown method {method}") },
            }));
        }
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// The tools: name, description, input schema.
pub fn tools() -> Value {
    let row = json!({ "type": "integer", "minimum": 0, "maximum": 3,
        "description": "0 303-1, 1 303-2, 2 808, 3 909" });
    let pattern = json!({ "type": "string",
        "description": "A1..D8 (bank and number); the row's selected pattern when left out" });
    let t = |name: &str, desc: &str, props: Value, req: &[&str]| {
        json!({ "name": name, "description": desc,
            "inputSchema": { "type": "object", "properties": props, "required": req } })
    };
    json!([
        t(
            "get_state",
            "The tempo, transport, mode, generator style, each row's selected pattern \
            (as pattern JSON) and every control's value.",
            json!({}),
            &[]
        ),
        t(
            "transport",
            "Play or stop.",
            json!({ "action": { "type": "string", "enum": ["play", "stop"] } }),
            &["action"]
        ),
        t(
            "set_tempo",
            "The tempo in BPM (20 to 500).",
            json!({ "bpm": { "type": "number" } }),
            &["bpm"]
        ),
        t(
            "list_controls",
            "Every control's id and value (0..127; switches 0/1; delay.steps 1..32, \
            pcf.pattern 0..54).",
            json!({}),
            &[]
        ),
        t(
            "set_control",
            "Sets a control by id (e.g. tb303_1.cutoff, tr909.bd_level, mixer3.mute, \
            delay.on) to an engine value.",
            json!({ "id": { "type": "string" }, "value": { "type": "integer" } }),
            &["id", "value"]
        ),
        t(
            "get_pattern",
            "A row's pattern as pattern JSON (the Copy Pattern text).",
            json!({ "row": row, "pattern": pattern }),
            &["row"]
        ),
        t(
            "set_pattern",
            "Writes pattern JSON (as get_pattern gives) into a row's pattern; one \
            write with Undo.",
            json!({ "row": row, "pattern": pattern, "json": { "type": "string" } }),
            &["row", "json"]
        ),
        t(
            "select_pattern",
            "Selects a row's pattern.",
            json!({ "row": row, "pattern": pattern }),
            &["row", "pattern"]
        ),
        t("list_styles", "The generator's styles.", json!({}), &[]),
        t(
            "generate",
            "Generates a new pattern in a style: one row, or all four rows with the \
            whole sound (tempo, knobs, mixer, effects).",
            json!({ "row": { "description": "0..3 or \"all\"" },
            "style": { "type": "string", "description": "a style id or name; the chosen one when left out" } }),
            &["row"]
        ),
        t(
            "save_groove",
            "Keeps all four rows' selected patterns and the sound as a groove.",
            json!({}),
            &[]
        ),
        t(
            "list_grooves",
            "The saved grooves, newest first.",
            json!({}),
            &[]
        ),
        t(
            "load_groove",
            "Loads a groove by its name (as list_grooves gives).",
            json!({ "name": { "type": "string" } }),
            &["name"]
        ),
        t(
            "song_mode",
            "Song mode on or off (the app's transport switch; a plugin's Song Mode).",
            json!({ "on": { "type": "boolean" } }),
            &["on"]
        ),
        t(
            "load_song",
            "Opens a song file (.rbs).",
            json!({ "path": { "type": "string" } }),
            &["path"]
        ),
        t(
            "save_song",
            "Saves the song: to `path`, else to its own file.",
            json!({ "path": { "type": "string" } }),
            &[]
        ),
        t("panic", "Stops every sound at once.", json!({}), &[]),
    ])
}

/// `A1`..`D8` or `0`..`31` as a pattern index.
fn parse_pattern(v: &Value) -> Option<u8> {
    if let Some(n) = v.as_u64() {
        return (n < 32).then_some(n as u8);
    }
    let s = v.as_str()?.trim().to_ascii_uppercase();
    let mut c = s.chars();
    let bank = c.next()? as i32 - 'A' as i32;
    let num: i32 = c.as_str().parse().ok()?;
    ((0..4).contains(&bank) && (1..=8).contains(&num)).then(|| (bank * 8 + num - 1) as u8)
}

fn row_of(args: &Value) -> Result<usize, String> {
    args.get("row")
        .and_then(Value::as_u64)
        .filter(|&r| r < 4)
        .map(|r| r as usize)
        .ok_or_else(|| "row must be 0..3".to_string())
}

impl App {
    /// Options > Remote Control Info...: whether it runs, its address, the token and the line
    /// that adds it to Claude Code.
    pub(crate) fn remote_window_ui(&mut self, ctx: &egui::Context) {
        if !self.remote_window {
            return;
        }
        let mut open = true;
        let port = self.remote_port();
        let token = self.settings.remote_token.clone();
        let on = self.settings.remote_on;
        let mut toggle = false;
        egui::Window::new("Remote Control")
            .id(egui::Id::unique("orb remote window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(
                    "An HTTP API and an MCP server for scripts and AI assistants on this \
                     computer only (127.0.0.1).",
                );
                ui.separator();
                match (on, port) {
                    (true, Some(p)) => {
                        let mcp = format!("http://127.0.0.1:{p}/mcp");
                        ui.label(format!("Running.  MCP: {mcp}"));
                        ui.label(format!("API: http://127.0.0.1:{p}/api/v1/tools"));
                        ui.horizontal(|ui| {
                            ui.label(format!("Token: {token}"));
                            if ui.button("Copy").clicked() {
                                ui.ctx().copy_text(token.clone());
                            }
                        });
                        let line = format!(
                            "claude mcp add --transport http openrb-338 {mcp} --header \
                             \"Authorization: Bearer {token}\""
                        );
                        ui.label("Add it to Claude Code:");
                        ui.code(&line);
                        if ui.button("Copy the line").clicked() {
                            ui.ctx().copy_text(line);
                        }
                    }
                    (true, None) => {
                        ui.label("Switched on, but not running (no free port?).");
                    }
                    _ => {
                        ui.label("Off.");
                    }
                }
                ui.separator();
                if ui.button(if on { "Turn off" } else { "Turn on" }).clicked() {
                    toggle = true;
                }
            });
        if toggle {
            self.command(crate::menu::Cmd::ToggleRemote);
        }
        if !open {
            self.remote_window = false;
        }
    }

    /// Starts or stops the server as the settings say, and runs the calls that came in.
    pub(crate) fn remote_tick(&mut self, ctx: &egui::Context) {
        if cfg!(target_arch = "wasm32") {
            return;
        }
        let want = self.settings.remote_on;
        if !want {
            self.remote = None;
            return;
        }
        if self.remote.is_none() && !self.remote_failed {
            if self.settings.remote_token.is_empty() {
                self.settings.set_remote_token(new_token());
                let _ = self.settings.save();
            }
            let ports: Vec<u16> = if self.is_plugin() {
                PLUGIN_PORTS.collect()
            } else {
                vec![APP_PORT]
            };
            let c = ctx.clone();
            match start(ports, self.settings.remote_token.clone(), move || {
                c.request_repaint()
            }) {
                Ok(s) => self.remote = Some(s),
                Err(e) => {
                    self.remote_failed = true;
                    self.fail(format!("Remote control: {e}"));
                }
            }
        }
        let calls: Vec<Call> = match &self.remote {
            Some(s) => s.calls.try_iter().collect(),
            None => return,
        };
        for c in calls {
            let r = self.remote_call(&c.tool, &c.args);
            let _ = c.reply.send(r);
        }
    }

    /// The port the server listens on, when it runs.
    pub fn remote_port(&self) -> Option<u16> {
        self.remote.as_ref().map(|s| s.port)
    }

    /// Runs tool `tool` with `args` (on the window's thread).
    pub fn remote_call(&mut self, tool: &str, args: &Value) -> Result<Value, String> {
        let need_song = |s: &Self| {
            if s.link.is_some() {
                Ok(())
            } else {
                Err("there is no song".to_string())
            }
        };
        let pat = |s: &Self, r: usize| -> Result<u8, String> {
            match args.get("pattern") {
                None | Some(Value::Null) => Ok(s.panel.rows[r].pattern),
                Some(v) => parse_pattern(v).ok_or_else(|| "pattern must be A1..D8".to_string()),
            }
        };
        let done = || Ok(json!({ "ok": true }));
        match tool {
            "get_state" => {
                need_song(self)?;
                let link = self.link.as_ref().unwrap();
                let rows: Vec<Value> = (0..4)
                    .map(|r| {
                        let p = self.panel.rows[r].pattern;
                        let text =
                            crate::pattern_json::to_json(r, link.pattern(r, p)).unwrap_or_default();
                        json!({ "row": r, "name": crate::menu::ROW_NAMES[r],
                            "pattern": crate::reborn::pattern_name(p), "json": text })
                    })
                    .collect();
                let controls: serde_json::Map<String, Value> = self
                    .panel
                    .control_values()
                    .into_iter()
                    .map(|(k, v)| (k, json!(v)))
                    .collect();
                Ok(json!({
                    "tempo_bpm": self.panel.transport.tempo as f64 / 1000.0,
                    "playing": self.panel.transport.playing,
                    "song_mode": self.panel.transport.song_mode,
                    "plugin": self.is_plugin(),
                    "style": crate::stylegen::styles()[self.gen_style].id,
                    "rows": rows,
                    "controls": controls,
                }))
            }
            "transport" => {
                need_song(self)?;
                let play = match args.get("action").and_then(Value::as_str) {
                    Some("play") => true,
                    Some("stop") => false,
                    _ => return Err("action must be play or stop".into()),
                };
                if play != self.panel.transport.playing {
                    self.panel.press(
                        if play {
                            "transport.play"
                        } else {
                            "transport.stop"
                        },
                        0.0,
                    );
                }
                done()
            }
            "set_tempo" => {
                need_song(self)?;
                let bpm = args
                    .get("bpm")
                    .and_then(Value::as_f64)
                    .ok_or("bpm is needed")?;
                self.panel.set_tempo((bpm * 1000.0).round() as i32);
                // the panel keeps the tempo in range: say what was set
                Ok(json!({ "ok": true, "tempo_bpm": self.panel.transport.tempo as f64 / 1000.0 }))
            }
            "list_controls" => Ok(json!(
                self.panel
                    .control_values()
                    .into_iter()
                    .map(|(k, v)| json!({ "id": k, "value": v }))
                    .collect::<Vec<_>>()
            )),
            "set_control" => {
                need_song(self)?;
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or("id is needed")?;
                let v = args
                    .get("value")
                    .and_then(Value::as_i64)
                    .ok_or("value is needed")?;
                if !self.panel.has_control(id) {
                    return Err(format!("no control {id} (see list_controls)"));
                }
                self.panel.set_value(id, v as i32);
                done()
            }
            "get_pattern" => {
                need_song(self)?;
                let r = row_of(args)?;
                let p = pat(self, r)?;
                let link = self.link.as_ref().unwrap();
                let text = crate::pattern_json::to_json(r, link.pattern(r, p))?;
                Ok(json!({ "row": r, "pattern": crate::reborn::pattern_name(p), "json": text }))
            }
            "set_pattern" => {
                need_song(self)?;
                let r = row_of(args)?;
                let p = pat(self, r)?;
                let text = args
                    .get("json")
                    .and_then(Value::as_str)
                    .ok_or("json is needed")?;
                let parsed =
                    crate::pattern_json::parse_for(text, crate::pattern_json::device_of_row(r))
                        .map_err(|e| format!("{e:?}"))?;
                self.write_pattern(r, p, &parsed.bytes, "Set Pattern");
                done()
            }
            "select_pattern" => {
                need_song(self)?;
                let r = row_of(args)?;
                let p = pat(self, r)?;
                match crate::drum_editor::Machine::of_row(r) {
                    Some(m) => {
                        self.drum_follow(m);
                        self.drum_editor_act(m, crate::drum_editor::DrumAct::Select(p));
                    }
                    None => {
                        self.editor_follow(r);
                        self.editor_act(r, crate::pattern_editor::Act::Select(p));
                    }
                }
                done()
            }
            "list_styles" => Ok(json!(
                crate::stylegen::styles()
                    .iter()
                    .map(
                        |s| json!({ "id": s.id, "name": s.name, "songs": s.songs, "thin": s.thin })
                    )
                    .collect::<Vec<_>>()
            )),
            "generate" => {
                need_song(self)?;
                if let Some(s) = args.get("style").and_then(Value::as_str) {
                    let i = crate::stylegen::styles()
                        .iter()
                        .position(|x| {
                            x.id.eq_ignore_ascii_case(s) || x.name.eq_ignore_ascii_case(s)
                        })
                        .ok_or_else(|| format!("no style {s} (see list_styles)"))?;
                    self.gen_style = i;
                }
                let all = args.get("row").and_then(Value::as_str) == Some("all");
                if all {
                    self.generate_rows();
                } else {
                    let r = row_of(args)?;
                    let p = self.panel.rows[r].pattern;
                    let style = &crate::stylegen::styles()[self.gen_style];
                    let shuffle = crate::stylegen::shuffle_flag(style, &mut self.rng);
                    let bytes = crate::menu::gen_row(style, r, shuffle, &mut self.rng);
                    self.gen_write(r, p, bytes, "Generate Pattern");
                }
                done()
            }
            "save_groove" => {
                need_song(self)?;
                self.save_groove();
                Ok(json!({ "ok": true, "status": self.status.clone() }))
            }
            "list_grooves" => {
                let list = self
                    .groove_folder()
                    .map(|d| crate::groove::list(&d))
                    .unwrap_or_default();
                Ok(json!(list.into_iter().map(|(_, n)| n).collect::<Vec<_>>()))
            }
            "load_groove" => {
                need_song(self)?;
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or("name is needed")?;
                let list = self
                    .groove_folder()
                    .map(|d| crate::groove::list(&d))
                    .unwrap_or_default();
                let (path, _) = list
                    .into_iter()
                    .find(|(_, n)| n == name)
                    .ok_or_else(|| format!("no groove named {name}"))?;
                self.load_groove(&path);
                done()
            }
            "song_mode" => {
                need_song(self)?;
                let on = args
                    .get("on")
                    .and_then(Value::as_bool)
                    .ok_or("on is needed")?;
                if let Some(e) = self.embed() {
                    e.set_mode(if on {
                        crate::embed::PluginMode::Song
                    } else {
                        crate::embed::PluginMode::Latch
                    });
                } else {
                    self.panel.set_switch("transport.mode", on as u8);
                }
                done()
            }
            "load_song" => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or("path is needed")?;
                self.open_song(std::path::Path::new(path));
                Ok(json!({ "ok": true, "status": self.status.clone() }))
            }
            "save_song" => {
                need_song(self)?;
                match args.get("path").and_then(Value::as_str) {
                    Some(p) => self.save_to(std::path::Path::new(p)),
                    None => match self.doc.path.clone() {
                        Some(p) => self.save_to(&p),
                        None => return Err("the song has no file yet: give a path".into()),
                    },
                }
                Ok(json!({ "ok": true, "status": self.status.clone() }))
            }
            "panic" => {
                self.command(crate::menu::Cmd::Panic);
                done()
            }
            _ => Err(format!("unknown tool {tool}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_parse_by_name_and_number() {
        assert_eq!(parse_pattern(&json!("A1")), Some(0));
        assert_eq!(parse_pattern(&json!("d8")), Some(31));
        assert_eq!(parse_pattern(&json!(9)), Some(9));
        assert_eq!(parse_pattern(&json!("E1")), None);
        assert_eq!(parse_pattern(&json!("A9")), None);
    }

    #[test]
    fn mcp_answers_initialize_list_and_calls() {
        let call = |name: &str, _args: Value| -> Result<Value, String> {
            if name == "panic" {
                Ok(json!({ "ok": true }))
            } else {
                Err("no".into())
            }
        };
        let init = mcp(
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-06-18" } }),
            &call,
        )
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "openrb-338");
        assert!(
            mcp(
                &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
                &call
            )
            .is_none()
        );
        let list = mcp(
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
            &call,
        )
        .unwrap();
        assert!(list["result"]["tools"].as_array().unwrap().len() >= 15);
        let ok = mcp(
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call",
            "params": { "name": "panic", "arguments": {} } }),
            &call,
        )
        .unwrap();
        assert_eq!(ok["result"]["isError"], false);
        let bad = mcp(
            &json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call",
            "params": { "name": "x" } }),
            &call,
        )
        .unwrap();
        assert_eq!(bad["result"]["isError"], true);
    }

    #[test]
    fn the_server_wants_the_token_and_answers_over_http() {
        let Ok(server) = start(17_338..17_360, "secret".into(), || {}) else {
            return; // no free port on this machine: nothing to test
        };
        let port = server.port;
        let get = |auth: &str| {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                s,
                "GET /api/v1/tools HTTP/1.1\r\nHost: x\r\n{auth}Content-Length: 0\r\n\r\n"
            )
            .unwrap();
            let mut out = String::new();
            s.read_to_string(&mut out).unwrap();
            out
        };
        assert!(get("").starts_with("HTTP/1.1 401"));
        let ok = get("Authorization: Bearer secret\r\n");
        assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
        assert!(ok.contains("get_state"));
    }
}
