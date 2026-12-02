//! Edit > Randomize 303 Pattern (this fork's addition, after upstream pull request 9): the
//! target 303 pattern gets a new random line through the path of Paste Pattern, so the song is
//! modified, the panel shows it and Undo puts the old line back.

use std::sync::Arc;

use eframe::egui::{self, Event, Modifiers, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::Cmd;
use orb_ui::model::Panel;
use orb_ui::random303::{self, Rng};

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
}

impl Harness {
    /// An app with the player's link and the empty song it starts with, its random numbers
    /// seeded with `seed`.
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

    /// Focuses row `r` (0..=3) and selects its pattern `p`.
    fn select(&mut self, r: usize, p: u8) {
        self.app
            .panel
            .press(&format!("pattern{}.pattern{}", r + 1, p + 1), 0.0);
        self.frame(vec![]);
    }

    fn pattern(&self, r: usize, p: u8) -> Vec<u8> {
        self.app.link.as_ref().unwrap().pattern(r, p).to_vec()
    }

    fn set(&mut self, r: usize, p: u8, bytes: &[u8]) {
        let link = self.app.link.as_mut().unwrap();
        link.set_pattern(r, p, bytes, &mut self.app.panel);
        self.frame(vec![]);
    }
}

/// A 303 pattern: shuffle on, length 12, an E minor line.
fn line() -> Vec<u8> {
    let mut p = vec![1, 12];
    for i in 0..16 {
        let n = [4, 7, 4, 11, 2, 4][i % 6];
        p.extend([n, 0, (i % 4 == 0) as u8, 0, 0, (i % 5 == 4) as u8]);
    }
    p
}

#[test]
fn randomize_writes_a_new_line_marks_the_song_and_undo_takes_it_back() {
    let mut h = Harness::new(7);
    h.set(1, 2, &line());
    h.select(1, 2);
    h.app.doc.modified = false;
    h.app.command(Cmd::Randomize303);
    h.frame(vec![]);
    let new = h.pattern(1, 2);
    assert_ne!(new, line());
    assert_eq!(&new[..2], &[1, 12], "the shuffle flag and the length stay");
    for s in new[2..].chunks(6) {
        assert!(s[0] <= 12 && s[1..].iter().all(|&b| b <= 1), "{s:?}");
    }
    assert_eq!(new[2] % 12, 4, "step 1 is the key note, E");
    assert!(h.app.doc.modified);
    assert_eq!(h.app.status.as_deref(), Some("303-2: A3 randomized"));
    assert_eq!(h.app.undo_name(), Some("Randomize 303 Pattern"));
    // the panel shows the new steps
    let shown = h.app.panel.synth[1].patterns[2][0];
    assert_eq!((shown.note, shown.rest), (new[2], new[7] != 0));
    // the other 303 is untouched
    assert!(orb_ui::link::is_empty_pattern(0, &h.pattern(0, 2)));
    h.app.command(Cmd::Undo);
    h.frame(vec![]);
    assert_eq!(h.pattern(1, 2), line());
}

#[test]
fn the_same_seed_gives_the_same_line_through_the_app() {
    let run = |seed| {
        let mut h = Harness::new(seed);
        h.set(0, 0, &line());
        h.select(0, 0);
        h.app.command(Cmd::Randomize303);
        h.pattern(0, 0)
    };
    assert_eq!(run(3), run(3));
    assert_eq!(run(3), random303::randomize(&line(), &mut Rng::new(3)));
    assert_ne!(run(3), run(4));
}

#[test]
fn a_drum_row_is_left_alone() {
    let mut h = Harness::new(1);
    h.select(2, 0);
    let before = h.pattern(2, 0);
    h.app.doc.modified = false;
    h.app.command(Cmd::Randomize303);
    assert_eq!(h.pattern(2, 0), before);
    assert!(!h.app.doc.modified);
    assert_eq!(
        h.app.status.as_deref(),
        Some("Randomize 303 Pattern: 808 is not a 303")
    );
    assert_eq!(h.app.undo_name(), None);
}

#[test]
fn ctrl_b_randomizes_the_focused_303() {
    let mut h = Harness::new(11);
    h.select(0, 0);
    let b = |pressed| Event::Key {
        key: egui::Key::B,
        physical_key: Some(egui::Key::B),
        pressed,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    h.frame(vec![b(true)]);
    h.frame(vec![b(false)]);
    assert!(!orb_ui::link::is_empty_pattern(0, &h.pattern(0, 0)));
    assert_eq!(h.app.undo_name(), Some("Randomize 303 Pattern"));
}
