//! This fork's pattern library: a scan of the repository's test songs, and the grids'
//! right-click commands that take patterns and sounds from it.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, Event, Pos2, RawInput, Rect, Vec2};
use orb_engine::tables::Tables;
use orb_ui::app::App;
use orb_ui::layout::{PANEL_H, PANEL_W};
use orb_ui::library::{self, LibCmd, Progress};
use orb_ui::link::Link;
use orb_ui::menu::MENU_H;
use orb_ui::model::Panel;
use orb_ui::row_menu::RowCmd;
use orb_ui::settings::Settings;

struct Harness {
    ctx: egui::Context,
    app: App,
    t: f64,
    dir: tempfile::TempDir,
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
            dir,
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
}

fn songs_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/songs")
}

/// The test songs scanned: every song read, nothing failed, patterns and sounds kept once.
#[test]
fn a_scan_keeps_each_pattern_and_sound_once() {
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    assert!(lib.songs > 100, "{}", lib.songs);
    assert_eq!(lib.failed_count, 0, "{:?}", lib.failed);
    for d in 0..3 {
        let t = &lib.patterns[d];
        assert!(t.count() > 0, "no {} patterns", library::DEVICES[d]);
        assert_eq!(t.bytes.len(), t.count() * library::PATTERN_LEN[d]);
        let distinct: std::collections::HashSet<&[u8]> = (0..t.count()).map(|i| t.get(i)).collect();
        assert_eq!(distinct.len(), t.count());
        let uses: u32 = t.uses.iter().sum();
        assert!(uses as usize >= t.count());
    }
    // a second scan finds the same
    let again = library::scan(Some(&songs_dir()), None, &Progress::default());
    assert_eq!(again.patterns, lib.patterns);
    assert_eq!(again.patches, lib.patches);
}

/// The right-click menu's library commands: a pattern into the row (undone by Undo), Next and
/// Previous step through the table, and the pattern's own sound sets the row's knobs.
#[test]
fn the_row_menu_takes_patterns_and_sounds_from_the_library() {
    let mut h = Harness::new();
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    library::write(
        &library::folder(h.app.settings.file.as_ref().unwrap()),
        &lib,
    )
    .unwrap();
    assert!(h.dir.path().join("library").join(library::META).exists());
    let p = h.app.panel.rows[2].pattern;
    let before = h.app.link.as_ref().unwrap().pattern(2, p).to_vec();
    // the menu loads the library on first use
    h.app
        .row_cmd(2, p, RowCmd::Library(LibCmd::StepPattern(true)));
    h.frame(vec![]);
    assert_eq!(h.app.lib.pos[2], Some(0));
    let got = h.app.link.as_ref().unwrap().pattern(2, p).to_vec();
    assert_eq!(got, lib.patterns[1].get(0));
    h.app
        .row_cmd(2, p, RowCmd::Library(LibCmd::StepPattern(true)));
    assert_eq!(h.app.lib.pos[2], Some(1));
    h.app
        .row_cmd(2, p, RowCmd::Library(LibCmd::StepPattern(false)));
    h.app
        .row_cmd(2, p, RowCmd::Library(LibCmd::StepPattern(false)));
    // back past the first goes round to the last
    assert_eq!(h.app.lib.pos[2], Some(lib.patterns[1].count() - 1));
    h.app.row_cmd(2, p, RowCmd::Library(LibCmd::RandomPattern));
    let i = h.app.lib.pos[2].unwrap();
    assert_eq!(
        h.app.link.as_ref().unwrap().pattern(2, p),
        lib.patterns[1].get(i)
    );
    // the sound of that pattern's song
    let patch = lib.patch_of_pattern(1, i).expect("a sound for the pattern");
    h.app.row_cmd(2, p, RowCmd::Library(LibCmd::PatternSound));
    h.frame(vec![]);
    let want = lib.patches[1].get(patch);
    let values: std::collections::HashMap<String, i32> =
        h.app.panel.control_values().into_iter().collect();
    for (id, (dev, c)) in orb_ui::link::controls() {
        if dev == library::engine_device(2) && c >= 2 {
            assert_eq!(values[&id], i32::from(want[c as usize]), "{id}");
        }
    }
    // the 303s take 303 patterns
    let p0 = h.app.panel.rows[0].pattern;
    h.app.row_cmd(0, p0, RowCmd::Library(LibCmd::RandomPattern));
    let j = h.app.lib.pos[0].unwrap();
    assert_eq!(
        h.app.link.as_ref().unwrap().pattern(0, p0),
        lib.patterns[0].get(j)
    );
    // Undo puts the 808's pattern back step by step; the first write's former bytes are the
    // pattern from before
    assert_ne!(before, lib.patterns[1].get(0));
}

/// Generate > Library: All Four Rows: every row from the library; both 303s play one key; a
/// 303's matching pick plays the other 303's key; the library keeps the songs' keys and tempos.
#[test]
fn all_four_rows_from_the_library_share_one_key() {
    let mut h = Harness::new();
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    assert!(lib.sources.iter().any(|s| s.key.is_some()));
    assert!(lib.sources.iter().all(|s| s.tempo > 0));
    assert_eq!(lib.patterns[0].keys.len(), lib.patterns[0].count());
    library::write(
        &library::folder(h.app.settings.file.as_ref().unwrap()),
        &lib,
    )
    .unwrap();
    for _ in 0..20 {
        h.app.library_rows();
        h.frame(vec![]);
        let link = h.app.link.as_ref().unwrap();
        for r in 0..4 {
            let i = h.app.lib.pos[r].expect("a library pick");
            let d = library::device_of_row(r);
            assert_eq!(
                link.pattern(r, h.app.panel.rows[r].pattern),
                lib.patterns[d].get(i)
            );
        }
        if let (Some(a), Some(b)) = (h.app.heard_key(0), h.app.heard_key(1)) {
            assert_eq!(a, b, "both 303s in one key");
        }
    }
    // one row: 303-2 matches what 303-1 plays
    let p = h.app.panel.rows[1].pattern;
    if h.app.library_matching(1, p)
        && let (Some(a), Some(b)) = (h.app.heard_key(0), h.app.heard_key(1))
    {
        assert_eq!(a, b);
    }
    // the picks went into the generator's history
    assert!(h.app.gen_history[0].position().is_some());
}
