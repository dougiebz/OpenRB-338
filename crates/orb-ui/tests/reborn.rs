//! This fork's ReBorn look (docs/ui_spec.md section 29), headless: View > ReBorn selects it and
//! the settings keep it, old settings files still load, the other skins are unchanged, the
//! grids show each row's current pattern and the playing step, and a click or a drag edits the
//! pattern through the pattern editors' path (the song is modified, Undo restores it).

use std::sync::{Arc, OnceLock};

use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_player::{Audio, CALL_FRAMES};
use orb_ui::app::App;
use orb_ui::drum_editor::{AC, Entry, Machine, cell};
use orb_ui::link::Link;
use orb_ui::menu::{Cmd, MENU_H};
use orb_ui::model::Panel;
use orb_ui::pattern_editor::{self as pe, Flag};
use orb_ui::reborn::Spot;
use orb_ui::settings::{Settings, Theme};
use orb_ui::skin::Skin;
use orb_ui::skin::reborn::{GAP, SIZE, SPLIT};

fn tables() -> Arc<Tables> {
    static T: OnceLock<Arc<Tables>> = OnceLock::new();
    T.get_or_init(|| Arc::new(Tables::new())).clone()
}

struct Harness {
    ctx: egui::Context,
    app: App,
    audio: Audio,
    time: f64,
}

impl Harness {
    /// The app with a new song in a window of the ReBorn panel's size and the menu bar, in
    /// ReBorn.
    fn new() -> Self {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let samples = rbm::standard::builtin_samples();
        let (link, audio) = Link::new(tables(), Some(samples.clone()));
        let mut app = App::with_link(Panel::new(), link, None);
        app.samples = Some(samples);
        app.menu = true;
        let mut h = Self {
            ctx,
            app,
            audio,
            time: 0.0,
        };
        h.app.command(Cmd::SetTheme(Theme::Reborn));
        h.calls(1);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.016;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(SIZE.x, SIZE.y + MENU_H),
            )),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.show(ui));
        out.textures_delta.clear();
    }

    fn calls(&mut self, n: usize) {
        let mut out = vec![0i16; 2 * CALL_FRAMES];
        for _ in 0..n {
            self.audio.render_i16(&mut out);
        }
        self.frame(vec![]);
    }

    fn button(p: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos: p,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }
    }

    fn click(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![Self::button(p, true)]);
        self.frame(vec![Self::button(p, false)]);
        self.frame(vec![]);
    }

    fn drag(&mut self, points: &[Pos2]) {
        let first = points[0];
        self.frame(vec![Event::PointerMoved(first)]);
        self.frame(vec![Self::button(first, true)]);
        for &p in &points[1..] {
            self.frame(vec![Event::PointerMoved(p)]);
        }
        let last = *points.last().unwrap();
        self.frame(vec![Self::button(last, false)]);
        self.frame(vec![]);
    }

    fn spot(&self, row: usize, s: Spot) -> Rect {
        self.app
            .reborn_spot(row, s)
            .unwrap_or_else(|| panic!("{s:?} of row {row} not drawn"))
    }

    fn pattern(&self, row: usize) -> Vec<u8> {
        let p = self.app.panel.rows[row].pattern;
        self.app.link.as_ref().unwrap().pattern(row, p).to_vec()
    }
}

fn temp_settings(text: Option<&str>) -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("OpenRB-338.toml");
    if let Some(t) = text {
        std::fs::write(&file, t).unwrap();
    }
    (dir, file)
}

/// View > ReBorn is selectable, saved as `theme = "reborn"` and taken by the next run; the
/// other skins are the ones they were; files without the key or from before ReBorn still load.
#[test]
fn reborn_is_selectable_and_saved_and_old_files_load() {
    let (_dir, file) = temp_settings(None);
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    let mut app = App::new(Panel::new(), None);
    app.settings = Settings::load_from(&file);
    app.command(Cmd::SetTheme(Theme::Reborn));
    assert_eq!(app.theme(), Theme::Reborn);
    let reborn = orb_ui::skin::reborn::reborn();
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(app.skin()),
        Arc::as_ptr(&reborn)
    ));
    assert_eq!(app.skin().layout().size, SIZE);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("theme = \"reborn\""), "{text}");
    assert_eq!(Settings::load_from(&file).theme, Theme::Reborn);
    // back to Photo: the photo skin, the panel's size
    app.command(Cmd::SetTheme(Theme::Photo));
    let photo = orb_ui::skin::svg::photo();
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(app.skin()),
        Arc::as_ptr(&photo)
    ));
    assert_eq!(app.skin().layout().size, Vec2::new(624.0, 510.0));
    // a new app with ReBorn saved draws ReBorn from its first frame
    let mut s = Settings::load_from(&file);
    s.set_theme(Theme::Reborn);
    s.save().unwrap();
    let mut app = App::new(Panel::new(), None);
    app.settings = Settings::load_from(&file);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(960.0, 532.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(app.skin()),
        Arc::as_ptr(&reborn)
    ));
    // files of before: no plugin_theme, the old themes; an unknown plugin_theme is Photo
    for (t, want) in [
        ("theme = \"modern\"\n", Theme::Modern),
        (
            "theme = \"classic\"\nstartup_sound = false\n",
            Theme::Classic,
        ),
        ("recent = []\n", Theme::Photo),
    ] {
        let (_d, f) = temp_settings(Some(t));
        let s = Settings::load_from(&f);
        assert_eq!((s.theme, s.plugin_theme), (want, Theme::Photo), "{t}");
    }
    for t in ["plugin_theme = \"classic\"\n", "plugin_theme = 3\n"] {
        let (_d, f) = temp_settings(Some(t));
        assert_eq!(Settings::load_from(&f).plugin_theme, Theme::Photo, "{t}");
    }
    let (_d, f) = temp_settings(Some("plugin_theme = \"modern\"\n"));
    assert_eq!(
        Settings::load_from(&f).plugin_theme,
        Theme::Modern,
        "the vector panel"
    );
    let (_d, f) = temp_settings(Some("plugin_theme = \"reborn\"\n"));
    let mut s = Settings::load_from(&f);
    assert_eq!(s.plugin_theme, Theme::Reborn);
    assert_eq!(s.theme, Theme::Photo, "the standalone's theme is its own");
    s.set_plugin_theme(Theme::Photo);
    s.save().unwrap();
    assert_eq!(Settings::load_from(&f).plugin_theme, Theme::Photo);
}

/// The grids sit in the inserted column beside their rows and show each row's current pattern.
#[test]
fn the_grids_show_the_current_patterns() {
    let mut h = Harness::new();
    for row in 0..4 {
        assert_eq!(
            h.app.reborn_shown(row).0,
            Some(h.app.panel.rows[row].pattern)
        );
    }
    // the grids are in the column, beside their rows
    let top = |row: usize| MENU_H + 50.0 + 115.0 * row as f32;
    for (row, s) in [
        (0, Spot::Note { step: 0, pitch: 12 }),
        (
            1,
            Spot::Flag {
                flag: Flag::Slide,
                step: 15,
            },
        ),
        (2, Spot::Drum { column: 1, step: 0 }),
        (
            3,
            Spot::Drum {
                column: AC,
                step: 15,
            },
        ),
    ] {
        let r = h.spot(row, s);
        assert!(r.left() > SPLIT && r.right() < SPLIT + GAP, "{row}: {r:?}");
        assert!(
            r.top() > top(row) && r.bottom() < top(row + 1),
            "{row}: {r:?}"
        );
    }
    // another pattern selected on the panel: the grid follows
    let c = h.spot(0, Spot::Note { step: 3, pitch: 7 });
    h.click(c.center());
    assert_eq!(pe::note(&h.pattern(0), 3), Some(7));
    h.app.panel.press("pattern1.pattern2", h.time);
    h.frame(vec![]);
    h.frame(vec![]);
    assert_eq!(h.app.panel.rows[0].pattern, 1);
    assert_eq!(h.app.reborn_shown(0).0, Some(1));
}

/// A click on a 303 note, a flag, a drum cell and the length arrows edits the row's pattern
/// through the editors' path: the song is modified, Undo restores it; a drag paints one change.
#[test]
fn clicks_and_drags_edit_through_the_pattern_path() {
    let mut h = Harness::new();
    // 303-1: a note, then Undo
    let before = h.pattern(0);
    let c = h.spot(0, Spot::Note { step: 2, pitch: 4 });
    h.click(c.center());
    let after = h.pattern(0);
    assert_eq!(pe::note(&after, 2), Some(4));
    assert!(h.app.doc.modified);
    assert_eq!(h.app.undo_name(), Some("Edit Pattern"));
    h.app.command(Cmd::Undo);
    h.frame(vec![]);
    assert_eq!(h.pattern(0), before);
    // a click on the lit note makes the step a rest
    h.click(c.center());
    h.click(c.center());
    assert_eq!(pe::note(&h.pattern(0), 2), None);
    // 303-2: accent on step 5
    let before = h.pattern(1);
    let c = h.spot(
        1,
        Spot::Flag {
            flag: Flag::Accent,
            step: 5,
        },
    );
    h.click(c.center());
    assert_eq!(
        pe::flag(&h.pattern(1), 5, Flag::Accent),
        !pe::flag(&before, 5, Flag::Accent)
    );
    // the length: one less, one more
    let n = pe::length(&h.pattern(1));
    h.click(h.spot(1, Spot::LengthDown).center());
    assert_eq!(pe::length(&h.pattern(1)), n - 1);
    h.click(h.spot(1, Spot::LengthUp).center());
    assert_eq!(pe::length(&h.pattern(1)), n);
    // 808: a drag along the BD row is one change
    let before = h.pattern(2);
    let from = h.spot(2, Spot::Drum { column: 1, step: 0 }).center();
    let to = h.spot(2, Spot::Drum { column: 1, step: 3 }).center();
    h.drag(&[from, to]);
    let after = h.pattern(2);
    let v = 1 - cell(&before, 0, 1).min(1);
    for st in 0..4 {
        assert_eq!(cell(&after, st, 1), v, "step {st}");
    }
    h.app.command(Cmd::Undo);
    h.frame(vec![]);
    assert_eq!(h.pattern(2), before, "the drag is one Undo");
    // 909: the entry switch on Flam, then a click enters a flam (3)
    h.click(h.spot(3, Spot::Entry(Entry::Flam)).center());
    assert_eq!(h.app.drum_editor(Machine::Tr909).entry, Entry::Flam);
    let c = h.spot(3, Spot::Drum { column: 2, step: 7 });
    h.click(c.center());
    assert_eq!(cell(&h.pattern(3), 7, 2), 3);
    // the AC row
    let c = h.spot(
        3,
        Spot::Drum {
            column: AC,
            step: 9,
        },
    );
    let was = cell(&h.pattern(3), 9, AC);
    h.click(c.center());
    assert_ne!(cell(&h.pattern(3), 9, AC), was);
}

/// While the song plays, each grid shows its row's playing step.
#[test]
fn the_playing_step_is_shown() {
    let mut h = Harness::new();
    h.app.panel.press("transport.play", h.time);
    h.frame(vec![]);
    // a frame draws the step the panel had when it drew (the engine's sync comes after)
    let mut seen = false;
    for _ in 0..60 {
        let mut out = vec![0i16; 2 * CALL_FRAMES];
        for _ in 0..4 {
            h.audio.render_i16(&mut out);
        }
        let (s303, s808) = (h.app.panel.playing_step303, h.app.panel.playing_step808);
        h.frame(vec![]);
        let shown = h.app.reborn_shown(2).1;
        assert_eq!(shown, s808);
        seen |= shown.is_some();
        for (k, step) in s303.into_iter().enumerate() {
            assert_eq!(h.app.reborn_shown(k).1, step);
        }
    }
    assert!(seen, "the 808's playing step was shown");
}

/// The photo, modern and classic skins are what they were: the ReBorn skin is the photo skin's
/// layout with the right column moved, and the photo skin itself is not widened.
#[test]
fn the_other_skins_are_unchanged() {
    let photo = orb_ui::skin::svg::photo();
    let modern = orb_ui::skin::svg::modern();
    assert_eq!(photo.layout().size, Vec2::new(624.0, 510.0));
    assert_eq!(modern.layout().size, Vec2::new(624.0, 510.0));
    let mixer = |s: &dyn Skin| s.layout().control("mixer1.level").unwrap().x;
    assert_eq!(mixer(&*photo), 466.0);
    assert_eq!(mixer(&*orb_ui::skin::reborn::reborn()), 466.0 + GAP);
}

/// This fork's menu bar icon: it opens ReBorn from the look on screen and closes it back to
/// that look (here Modern), saved as View's choice is.
#[test]
fn the_menu_bar_icon_opens_and_closes_reborn() {
    let (_dir, file) = temp_settings(None);
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    let mut app = App::new(Panel::new(), None);
    app.settings = Settings::load_from(&file);
    // the drawer opens on the look it is in: Modern's panel with Modern, Photo's with Photo
    app.command(Cmd::SetTheme(Theme::Modern));
    app.command(Cmd::ToggleReborn);
    assert_eq!(app.theme(), Theme::RebornModern);
    assert_eq!(Settings::load_from(&file).theme, Theme::RebornModern);
    app.command(Cmd::ToggleReborn);
    assert_eq!(app.theme(), Theme::Modern, "back to the look it left");
    app.command(Cmd::SetTheme(Theme::Photo));
    app.command(Cmd::ToggleReborn);
    assert_eq!(app.theme(), Theme::Reborn);
    app.command(Cmd::ToggleReborn);
    assert_eq!(app.theme(), Theme::Photo);
    // with nothing to go back to: Photo
    let mut app = App::new(Panel::new(), None);
    app.settings = Settings::load_from(&file);
    app.command(Cmd::SetTheme(Theme::Reborn));
    app.command(Cmd::ToggleReborn);
    assert_eq!(app.theme(), Theme::Photo);
}

/// This fork's lane generator buttons: GEN writes a generated pattern on its row only, and <
/// brings back the row's earlier one.
#[test]
fn the_lane_buttons_generate_for_their_row() {
    use orb_ui::reborn::LaneButton;
    let mut h = Harness::new();
    let before = [h.pattern(0), h.pattern(2)];
    h.click(h.spot(2, Spot::Lane(LaneButton::Generate)).center());
    let first = h.pattern(2);
    assert_ne!(first, before[1], "GEN on the 808's row writes its pattern");
    assert_eq!(h.pattern(0), before[0], "303-1 untouched");
    h.click(h.spot(2, Spot::Lane(LaneButton::Generate)).center());
    assert_ne!(h.pattern(2), first);
    h.click(h.spot(2, Spot::Lane(LaneButton::Back)).center());
    assert_eq!(h.pattern(2), first, "< brings back the first");
    // a 303 row has them too
    h.click(h.spot(0, Spot::Lane(LaneButton::Generate)).center());
    assert_ne!(h.pattern(0), before[0]);
}

/// This fork's drawer handle: a tab on the seam beside the 909 opens the ReBorn drawer and,
/// moved to the drawer's edge, closes it again.
#[test]
fn the_drawer_handle_opens_and_closes_reborn() {
    let mut h = Harness::new();
    h.app.command(Cmd::SetTheme(Theme::Modern));
    h.frame(vec![]);
    h.frame(vec![]);
    let tab = h.app.drawer_handle_rect().expect("the handle is drawn");
    h.click(tab.center());
    assert_eq!(h.app.theme(), Theme::RebornModern);
    h.frame(vec![]);
    let tab = h.app.drawer_handle_rect().expect("the handle is drawn");
    h.click(tab.center());
    assert_eq!(h.app.theme(), Theme::Modern, "closed again");
}

/// This fork's octave arrows: the 303 roll moves an octave up and down (three octaves); a
/// click puts the note at the pitch shown (Up or Down set), a second click on it makes a rest.
#[test]
fn the_octave_arrows_move_the_303_roll() {
    let mut h = Harness::new();
    assert_eq!(h.app.reborn_octave(0), 0);
    let up = h.spot(0, Spot::OctaveUp);
    h.click(up.center());
    assert_eq!(h.app.reborn_octave(0), 1);
    h.click(up.center());
    assert_eq!(h.app.reborn_octave(0), 1, "C3 is the top octave");
    // the lowest key shown is now C3: semitone 12 + 2 = D3, the note D with Up
    let c = h.spot(0, Spot::Note { step: 1, pitch: 2 });
    h.click(c.center());
    let b = h.pattern(0);
    assert_eq!(orb_ui::big_editor::semi_of(&b, 1), Some(14));
    assert_eq!(pe::note(&b, 1), Some(2));
    assert!(pe::flag(&b, 1, Flag::Up));
    // down two octaves: C1 .. C2, the note with Down
    let down = h.spot(0, Spot::OctaveDown);
    h.click(down.center());
    h.click(down.center());
    h.click(down.center());
    assert_eq!(h.app.reborn_octave(0), -1);
    let c = h.spot(0, Spot::Note { step: 4, pitch: 7 });
    h.click(c.center());
    let b = h.pattern(0);
    assert_eq!(orb_ui::big_editor::semi_of(&b, 4), Some(-5));
    assert!(pe::flag(&b, 4, Flag::Down));
    // a click on the lit note makes the step a rest
    h.click(c.center());
    assert_eq!(orb_ui::big_editor::semi_of(&h.pattern(0), 4), None);
    // the other 303's roll did not move
    assert_eq!(h.app.reborn_octave(1), 0);
}

#[test]
fn the_transpose_arrows_move_the_303_pattern_a_semitone() {
    let mut h = Harness::new();
    // B (pitch 11) at step 0 and the top C (12) at step 1, in the C2-C3 roll
    h.click(h.spot(0, Spot::Note { step: 0, pitch: 11 }).center());
    h.click(h.spot(0, Spot::Note { step: 1, pitch: 12 }).center());
    let b = h.pattern(0);
    assert_eq!(orb_ui::big_editor::semi_of(&b, 0), Some(11));
    assert_eq!(orb_ui::big_editor::semi_of(&b, 1), Some(12));
    h.click(h.spot(0, Spot::TransposeUp).center());
    let b = h.pattern(0);
    assert_eq!(orb_ui::big_editor::semi_of(&b, 0), Some(12));
    assert_eq!(
        orb_ui::big_editor::semi_of(&b, 1),
        Some(13),
        "the top C goes up to C# with Up, not round to the low C"
    );
    h.click(h.spot(0, Spot::TransposeDown).center());
    h.click(h.spot(0, Spot::TransposeDown).center());
    let b = h.pattern(0);
    assert_eq!(orb_ui::big_editor::semi_of(&b, 0), Some(10));
    assert_eq!(orb_ui::big_editor::semi_of(&b, 1), Some(11));
    // the other 303 is untouched
    assert_eq!(orb_ui::big_editor::semi_of(&h.pattern(1), 0), None);
}
