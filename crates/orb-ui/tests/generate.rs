//! The Generate menu (this fork's addition): Generate Pattern writes a new pattern of the chosen
//! style into the target row through the path of Paste Pattern, and Generate All Four Rows writes
//! every row's selected pattern and sets the tempo from the style.

use std::sync::Arc;

use eframe::egui::{self, Event, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::Cmd;
use orb_ui::model::Panel;
use orb_ui::random303::Rng;
use orb_ui::stylegen;

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
}

impl Harness {
    fn new(seed: u64) -> Self {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, _audio) = Link::new(Arc::new(Tables::new()), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.rng = Rng::new(seed);
        let mut h = Self { ctx, app, t: 0.0 };
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.t += 0.016;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(PANEL_W, PANEL_H))),
            time: Some(self.t),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    fn pattern(&self, r: usize, p: u8) -> Vec<u8> {
        self.app.link.as_ref().unwrap().pattern(r, p).to_vec()
    }

    fn style(&mut self, id: &str) {
        let i = stylegen::styles().iter().position(|s| s.id == id).unwrap();
        self.app.command(Cmd::GenStyle(i));
    }
}

#[test]
fn generate_pattern_fills_the_focused_row_and_undo_restores_it() {
    let mut h = Harness::new(9);
    h.style("house");
    for r in 0..4 {
        h.app
            .panel
            .press(&format!("pattern{}.pattern1", r + 1), 0.0);
        h.frame(vec![]);
        let before = h.pattern(r, 0);
        h.app.command(Cmd::GeneratePattern);
        h.frame(vec![]);
        let after = h.pattern(r, 0);
        assert_ne!(before, after, "row {r}");
        assert!(h.app.doc.modified);
        assert_eq!(h.app.undo_name(), Some("Generate Pattern"));
        h.app.command(Cmd::Undo);
        h.frame(vec![]);
        assert_eq!(h.pattern(r, 0), before, "row {r} after Undo");
    }
}

#[test]
fn generate_all_four_rows_writes_every_row_and_sets_a_style_tempo() {
    let mut h = Harness::new(4);
    h.style("drum_and_bass");
    let before: Vec<Vec<u8>> = (0..4).map(|r| h.pattern(r, 0)).collect();
    h.app.command(Cmd::GenerateRows);
    h.frame(vec![]);
    for (r, b) in before.iter().enumerate() {
        assert_ne!(&h.pattern(r, 0), b, "row {r}");
    }
    let bpm = h.app.panel.transport.tempo / 1000;
    assert!((140..=200).contains(&bpm), "drum and bass tempo {bpm}");
}

#[test]
fn the_generated_sound_reaches_controls_the_panel_has() {
    let mut h = Harness::new(8);
    for st in stylegen::styles() {
        let set = stylegen::gen_settings(st, &mut h.app.rng);
        for (id, _) in &set.controls {
            assert!(h.app.panel.has_control(id), "{}: {id}", st.id);
        }
    }
    h.style("techno");
    h.app.command(Cmd::GenerateRows);
    h.frame(vec![]);
    // the levels stay audible
    for c in 1..=4 {
        let v = orb_ui::behavior::fader_send(h.app.panel.fader(&format!("mixer{c}.level")));
        assert!(v >= 70, "mixer{c} level {v}");
    }
    assert!(orb_ui::behavior::knob_send(h.app.panel.knob("tr909.bd_level")) >= 48);
}

#[test]
fn ctrl_or_cmd_r_generates_all_four_rows() {
    let mut h = Harness::new(6);
    let before: Vec<Vec<u8>> = (0..4).map(|r| h.pattern(r, 0)).collect();
    let e = |pressed| Event::Key {
        key: egui::Key::R,
        physical_key: Some(egui::Key::R),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    h.frame(vec![e(true)]);
    h.frame(vec![e(false)]);
    for (r, b) in before.iter().enumerate() {
        assert_ne!(&h.pattern(r, 0), b, "row {r}");
    }
    assert_eq!(h.app.undo_name(), Some("Generate All Four Rows"));
}

/// This fork's solo keys: Ctrl/Cmd+2 leaves the 303-2 alone; again, every channel is on.
#[test]
fn ctrl_or_cmd_digit_solos_a_channel() {
    let mut h = Harness::new(3);
    let key = |pressed| Event::Key {
        key: egui::Key::Num2,
        physical_key: Some(egui::Key::Num2),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    let on = |h: &Harness| -> Vec<bool> {
        (1..=4)
            .map(|c| h.app.panel.toggle_on(&format!("mixer{c}.mute")))
            .collect()
    };
    assert_eq!(on(&h), vec![true; 4]);
    h.frame(vec![key(true)]);
    h.frame(vec![key(false)]);
    assert_eq!(on(&h), vec![false, true, false, false], "303-2 alone");
    h.frame(vec![key(true)]);
    h.frame(vec![key(false)]);
    assert_eq!(on(&h), vec![true; 4], "again: every channel on");
}

/// This fork's live keys (the keyboard's path, in the standalone app, Program Synth mode): 1
/// mutes and unmutes 303-1's mixer channel, Shift+2 solos 303-2 and again turns every channel
/// on, Shift+5 turns the Delay on and off, F4 mutes the 909.
#[test]
fn the_live_keys_mute_solo_and_switch_the_effects() {
    let mut h = Harness::new(2);
    let key = |k: egui::Key, pressed, shift: bool| Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers: if shift {
            egui::Modifiers::SHIFT
        } else {
            egui::Modifiers::NONE
        },
    };
    let mut tap = |h: &mut Harness, k, shift| {
        h.frame(vec![key(k, true, shift)]);
        h.frame(vec![key(k, false, shift)]);
    };
    let on = |h: &Harness, c: usize| h.app.panel.toggle_on(&format!("mixer{c}.mute"));
    let was = on(&h, 1);
    tap(&mut h, egui::Key::Num1, false);
    assert_ne!(on(&h, 1), was, "1 flips channel 1");
    tap(&mut h, egui::Key::Num1, false);
    assert_eq!(on(&h, 1), was, "and back");
    tap(&mut h, egui::Key::Num2, true);
    assert_eq!(
        (1..=4).map(|c| on(&h, c)).collect::<Vec<_>>(),
        vec![false, true, false, false],
        "Shift+2: 303-2 alone"
    );
    tap(&mut h, egui::Key::Num2, true);
    assert!(
        (1..=4).all(|c| on(&h, c)),
        "Shift+2 again: every channel on"
    );
    tap(&mut h, egui::Key::F4, false);
    assert!(!on(&h, 4), "F4 mutes the 909");
    let delay = h.app.panel.toggle_on("delay.on");
    tap(&mut h, egui::Key::Num5, true);
    assert_ne!(
        h.app.panel.toggle_on("delay.on"),
        delay,
        "Shift+5 flips the Delay"
    );
}

/// This fork's generator history: every Generate is kept per row; Previous and Next Generated
/// write the kept patterns back, each one write with Undo.
#[test]
fn previous_and_next_generated_bring_back_earlier_results() {
    let mut h = Harness::new(12);
    h.app.panel.press("pattern1.pattern1", 0.0);
    h.frame(vec![]);
    let mut made = Vec::new();
    for _ in 0..3 {
        h.app.command(Cmd::GeneratePattern);
        h.frame(vec![]);
        made.push(h.pattern(0, 0));
    }
    assert_eq!(h.app.gen_history[0].position(), Some((3, 3)));
    h.app.command(Cmd::GenStep(false));
    h.frame(vec![]);
    assert_eq!(h.pattern(0, 0), made[1]);
    h.app.command(Cmd::GenStep(false));
    h.frame(vec![]);
    assert_eq!(h.pattern(0, 0), made[0], "the first result back");
    assert_eq!(h.app.undo_name(), Some("Previous Generated"));
    h.app.command(Cmd::GenStep(false));
    h.frame(vec![]);
    assert_eq!(h.pattern(0, 0), made[0], "nothing before the first");
    h.app.command(Cmd::GenStep(true));
    h.frame(vec![]);
    assert_eq!(h.pattern(0, 0), made[1]);
    // the other rows have their own histories
    assert_eq!(h.app.gen_history[2].position(), None);
}
