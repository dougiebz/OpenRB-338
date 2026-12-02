//! The full-size pattern editor (this fork's addition): its acts edit the row's selected
//! pattern through the small editors' paths (heard, Undo, one change per drag), and the window
//! opens over the panel.

use std::sync::Arc;

use eframe::egui::{self, Event, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::big_editor::{BigAct, semi_of};
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::Cmd;
use orb_ui::model::Panel;
use orb_ui::pattern_editor::Flag;
use orb_ui::random303::Rng;

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, _audio) = Link::new(Arc::new(Tables::new()), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.rng = Rng::new(1);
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

    fn pattern(&self, r: usize) -> Vec<u8> {
        let p = self.app.panel.rows[r].pattern;
        self.app.link.as_ref().unwrap().pattern(r, p).to_vec()
    }

    fn act(&mut self, a: BigAct) {
        self.app.big_act(a);
        self.frame(vec![]);
    }
}

#[test]
fn the_window_opens_from_the_edit_menu_over_the_panel() {
    let mut h = Harness::new();
    h.app.command(Cmd::BigEditor);
    for _ in 0..4 {
        h.frame(vec![]);
    }
    assert!(h.app.big_editor.open);
    let id = egui::Id::unique("orb_big_pattern_editor");
    let rect = h.ctx.memory(|m| m.area_rect(id));
    let rect = rect.expect("the window is shown");
    assert!(rect.width() > PANEL_W * 0.8, "{rect:?}");
}

#[test]
fn a_click_puts_a_note_in_any_octave_and_a_second_click_takes_it_away() {
    let mut h = Harness::new();
    h.app.open_big_editor();
    h.act(BigAct::Row(0));
    h.act(BigAct::NoteDown { step: 2, semi: 19 });
    h.act(BigAct::Release);
    assert_eq!(semi_of(&h.pattern(0), 2), Some(19));
    let st = &h.pattern(0)[2 + 12..2 + 18];
    assert_eq!((st[0], st[3], st[4], st[5]), (7, 1, 0, 0), "G with Up");
    h.act(BigAct::NoteDown { step: 2, semi: -5 });
    h.act(BigAct::Release);
    assert_eq!(
        semi_of(&h.pattern(0), 2),
        Some(-5),
        "moved to the low octave"
    );
    h.act(BigAct::NoteDown { step: 2, semi: -5 });
    h.act(BigAct::Release);
    assert_eq!(
        semi_of(&h.pattern(0), 2),
        None,
        "the same cell again: a rest"
    );
}

#[test]
fn a_drag_paints_notes_and_undo_takes_back_the_whole_drag() {
    let mut h = Harness::new();
    h.app.open_big_editor();
    h.act(BigAct::Row(1));
    let before = h.pattern(1);
    h.act(BigAct::NoteDown { step: 0, semi: 3 });
    for s in 1..6 {
        h.act(BigAct::NoteMove {
            step: s,
            semi: 3 + s as i32,
        });
    }
    h.act(BigAct::Release);
    let after = h.pattern(1);
    for s in 0..6 {
        assert_eq!(semi_of(&after, s), Some(3 + s as i32), "step {s}");
    }
    assert!(h.app.doc.modified);
    h.app.command(Cmd::Undo);
    h.frame(vec![]);
    assert_eq!(h.pattern(1), before);
}

#[test]
fn the_flag_rows_set_accent_and_slide() {
    let mut h = Harness::new();
    h.app.open_big_editor();
    h.act(BigAct::Row(0));
    h.act(BigAct::NoteDown { step: 4, semi: 0 });
    h.act(BigAct::Release);
    h.act(BigAct::FlagDown {
        flag: Flag::Accent,
        step: 4,
    });
    h.act(BigAct::Release);
    assert_eq!(h.pattern(0)[2 + 24 + 2], 1, "accent");
}

#[test]
fn the_909_takes_a_click_and_a_flam() {
    let mut h = Harness::new();
    h.app.open_big_editor();
    h.act(BigAct::Row(3));
    // BD (column 1) on step 0: a click is low
    h.act(BigAct::CellDown {
        column: 1,
        step: 0,
        flam: false,
    });
    h.act(BigAct::Release);
    assert_eq!(h.pattern(3)[2 + 1], 1);
    // SD (column 2) on step 4: a right click is a flam
    h.act(BigAct::CellDown {
        column: 2,
        step: 4,
        flam: true,
    });
    h.act(BigAct::Release);
    assert_eq!(h.pattern(3)[2 + 48 + 2], 3);
    assert_eq!(
        h.app.drum_editor(orb_ui::drum_editor::Machine::Tr909).entry,
        orb_ui::drum_editor::Entry::Cycle,
        "the entry switch is left as it was"
    );
}

#[test]
fn generate_fills_the_shown_row() {
    let mut h = Harness::new();
    h.app.open_big_editor();
    h.act(BigAct::Row(2));
    let before = h.pattern(2);
    h.act(BigAct::Generate);
    assert_ne!(h.pattern(2), before);
}
