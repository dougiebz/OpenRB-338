//! This fork's Panic in the standalone app: the button at the right end of the menu bar and
//! Ctrl/Cmd+Period stop a held note and change nothing else.

use std::sync::Arc;

use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use orb_engine::song::Device;
use orb_engine::tables::Tables;
use orb_player::{Audio, CALL_FRAMES, Command};
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::{MENU_H, PANIC_TEXT};
use orb_ui::model::Panel;

struct Harness {
    ctx: egui::Context,
    app: App,
    audio: Audio,
    t: f64,
    texts: Vec<(String, Rect)>,
}

impl Harness {
    fn new() -> Self {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, audio) = Link::new(Arc::new(Tables::new()), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.menu = true;
        let mut h = Self {
            ctx,
            app,
            audio,
            t: 0.0,
            texts: Vec::new(),
        };
        h.frame(vec![]);
        h.render(4);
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
        self.texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => {
                    Some((t.galley.text().to_string(), t.visual_bounding_rect()))
                }
                _ => None,
            })
            .collect();
    }

    /// `calls` audio calls; the peak of their output.
    fn render(&mut self, calls: usize) -> i32 {
        let mut out = vec![0i16; 2 * CALL_FRAMES * calls];
        for c in out.chunks_mut(2 * CALL_FRAMES) {
            self.audio.render_i16(c);
        }
        out.iter().map(|v| (*v as i32).abs()).max().unwrap_or(0)
    }

    /// A 303 note held (note mode's path, which the standalone's link takes too).
    fn hold(&mut self) {
        self.app.link.as_mut().unwrap().send([Command::Note {
            device: Device::Tb303_1,
            note: 36,
            velocity: 100,
        }]);
        assert!(self.render(2) > 1000, "the note sounds");
    }

    fn click(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos: p,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
}

#[test]
fn the_panic_button_is_at_the_right_end_of_the_menu_bar_and_stops_the_sound() {
    let mut h = Harness::new();
    let r = h
        .texts
        .iter()
        .find(|t| t.0 == PANIC_TEXT)
        .expect("the Panic button is drawn")
        .1;
    assert!(r.right() > PANEL_W - 80.0, "at the right end: {r:?}");
    assert!(r.bottom() <= MENU_H, "in the menu bar: {r:?}");
    h.hold();
    let live = h.app.link.as_mut().unwrap().player().snapshot().live;
    h.click(r.center());
    assert_eq!(h.render(1), 0, "silent after the click");
    assert_eq!(h.render(10), 0, "and after");
    assert_eq!(
        h.app.status.as_deref(),
        Some("Panic: every note and sound stopped")
    );
    assert_eq!(h.app.link.as_mut().unwrap().player().snapshot().live, live);
}

#[test]
fn ctrl_period_is_the_panic() {
    let mut h = Harness::new();
    h.hold();
    h.frame(vec![Event::Key {
        key: Key::Period,
        physical_key: Some(Key::Period),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    }]);
    assert_eq!(h.render(1), 0, "silent after Ctrl/Cmd+Period");
    // the plain Period is the 303 pitch key, not the Panic
    h.hold();
    h.frame(vec![Event::Key {
        key: Key::Period,
        physical_key: Some(Key::Period),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    assert!(
        h.render(1) > 1000,
        "the plain Period leaves the note sounding"
    );
}
