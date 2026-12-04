//! This fork's window fit in the standalone app: no letterbox. A View change to a panel of
//! another size asks the window for the new panel at the old panel's scale; a window resized
//! to another shape is asked, once the resize settles, for the panel's shape at the scale it
//! took.

use std::sync::Arc;

use eframe::egui::{self, Pos2, RawInput, Rect, Vec2, ViewportCommand};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::link::Link;
use orb_ui::menu::{Cmd, MENU_H};
use orb_ui::model::Panel;
use orb_ui::settings::{Settings, Theme};

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
    size: Vec2,
    _dir: tempfile::TempDir,
}

impl Harness {
    fn new(size: Vec2) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, _audio) = Link::new(Arc::new(Tables::new()), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.menu = true;
        app.settings = Settings::load_from(&dir.path().join("OpenRB-338.toml"));
        Self {
            ctx,
            app,
            t: 0.0,
            size,
            _dir: dir,
        }
    }

    /// One frame `dt` seconds after the last; the viewport commands it gave.
    fn frame(&mut self, dt: f64) -> Vec<ViewportCommand> {
        self.t += dt;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.t),
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
        out.viewport_output
            .values()
            .flat_map(|v| v.commands.clone())
            .collect()
    }
}

fn inner_sizes(c: &[ViewportCommand]) -> Vec<Vec2> {
    c.iter()
        .filter_map(|c| match c {
            ViewportCommand::InnerSize(s) => Some(*s),
            _ => None,
        })
        .collect()
}

#[test]
fn a_window_of_the_panels_shape_is_left_alone() {
    let mut h = Harness::new(Vec2::new(PANEL_W, PANEL_H + MENU_H));
    for _ in 0..5 {
        assert!(inner_sizes(&h.frame(0.1)).is_empty());
    }
}

#[test]
fn a_letterboxed_window_snaps_to_the_panel_once_the_resize_settles() {
    // twice as wide as the panel's shape at 1:1 height: the width shrinks to it
    let mut h = Harness::new(Vec2::new(2.0 * PANEL_W, PANEL_H + MENU_H));
    let mut asked = Vec::new();
    for _ in 0..10 {
        asked.extend(inner_sizes(&h.frame(0.1)));
    }
    assert_eq!(asked, vec![Vec2::new(PANEL_W, PANEL_H + MENU_H).round()]);
}

#[test]
fn reborn_from_the_menu_bar_icon_widens_the_window_at_the_same_scale() {
    let mut h = Harness::new(Vec2::new(PANEL_W, PANEL_H + MENU_H));
    h.app.command(Cmd::SetTheme(Theme::Photo));
    for _ in 0..3 {
        h.frame(0.1);
    }
    h.app.command(Cmd::ToggleReborn);
    let asked = inner_sizes(&h.frame(0.016));
    let size = orb_ui::skin::reborn::SIZE;
    assert_eq!(asked, vec![Vec2::new(size.x, size.y + MENU_H).round()]);
}

#[test]
fn a_second_resize_to_the_same_scale_is_snapped_again() {
    // widened, snapped back, then widened again by dragging only the side: the scale (the
    // height's) is the same, so the size wanted is the one asked for before; it is asked again
    let mut h = Harness::new(Vec2::new(2.0 * PANEL_W, PANEL_H + MENU_H));
    let fit = Vec2::new(PANEL_W, PANEL_H + MENU_H).round();
    let mut asked = Vec::new();
    for _ in 0..10 {
        asked.extend(inner_sizes(&h.frame(0.1)));
    }
    assert_eq!(asked, vec![fit]);
    h.size = fit;
    for _ in 0..10 {
        assert!(inner_sizes(&h.frame(0.1)).is_empty());
    }
    h.size = Vec2::new(1.5 * PANEL_W, PANEL_H + MENU_H);
    let mut asked = Vec::new();
    for _ in 0..10 {
        asked.extend(inner_sizes(&h.frame(0.1)));
    }
    assert_eq!(asked, vec![fit], "the second widening snaps back too");
}

#[test]
fn a_window_the_system_will_not_resize_is_not_asked_over_and_over() {
    // the window stays wide whatever is asked (a size the screen or the system refuses)
    let mut h = Harness::new(Vec2::new(2.0 * PANEL_W, PANEL_H + MENU_H));
    let mut asked = Vec::new();
    for _ in 0..30 {
        asked.extend(inner_sizes(&h.frame(0.1)));
    }
    assert_eq!(asked.len(), 1);
}
