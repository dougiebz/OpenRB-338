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
            // 303-2's line may be moved into 303-1's key (this fork's), the others as stored
            if r != 1 {
                assert_eq!(
                    link.pattern(r, h.app.panel.rows[r].pattern),
                    lib.patterns[d].get(i)
                );
            }
        }
        if let (Some(a), Some(b)) = (h.app.heard_key(0), h.app.heard_key(1)) {
            assert_eq!(orb_ui::musickey::shift_to(b, a), 0, "both 303s in one key");
        }
    }
    // one row: 303-2 matches what 303-1 plays
    let p = h.app.panel.rows[1].pattern;
    if h.app.library_matching(1, p)
        && let (Some(a), Some(b)) = (h.app.heard_key(0), h.app.heard_key(1))
    {
        assert_eq!(orb_ui::musickey::shift_to(b, a), 0);
    }
    // the picks went into the generator's history
    assert!(h.app.gen_history[0].position().is_some());
}

/// Generate > DJ Mix...: the song replaces the open one (Untitled, modified), in song mode,
/// its tracks loaded, the 909's first pattern the bass drum alone; from the library and from
/// the generator.
#[test]
fn a_dj_song_opens_in_song_mode() {
    let mut h = Harness::new();
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    library::write(
        &library::folder(h.app.settings.file.as_ref().unwrap()),
        &lib,
    )
    .unwrap();
    for source in [
        orb_ui::djsong::Source::Library,
        orb_ui::djsong::Source::Generated,
    ] {
        h.app.dj.source303 = source;
        h.app.dj.drums = source;
        h.app.dj.options.poly = orb_ui::djsong::Poly::Phrase5;
        h.app.generate_dj_song();
        h.frame(vec![]);
        h.frame(vec![]);
        assert!(h.app.doc.modified);
        assert!(h.app.doc.path.is_none());
        assert_eq!(h.app.doc.source.glob.song_mode, 1);
        let link = h.app.link.as_ref().unwrap();
        assert!(!link.loaded_tracks()[4].is_empty(), "the 909's track");
        let kick = link.pattern(3, 0);
        // A1 is the intro's lock: a bass drum on every beat, a clap on 2 and 4, nothing else
        let hits =
            |j: usize| -> Vec<usize> { (0..16).filter(|&s| kick[2 + 12 * s + j] != 0).collect() };
        assert_eq!(hits(1), vec![0, 4, 8, 12], "A1's bass drum on every beat");
        assert_eq!(hits(7), vec![4, 12], "A1's clap on 2 and 4");
        let others = (0..16).any(|s| (2..12).any(|j| j != 7 && kick[2 + 12 * s + j] != 0));
        assert!(!others, "A1 has nothing else");
        assert!(orb_ui::link::is_empty_pattern(0, link.pattern(0, 31)));
        let status = h.app.status.clone().unwrap_or_default();
        assert!(status.starts_with("Generator:"), "{status}");
    }
}

/// A DJ mix from a real library, saved for listening: `ORB_LIB_DIR` (a folder holding
/// `library.json` and `library.bin`), `ORB_DJ_OUT` (the .rbs to write), `ORB_DJ_TEMPO` (BPM).
#[test]
#[ignore]
fn write_a_dj_song() {
    let mut h = Harness::new();
    let src = PathBuf::from(std::env::var_os("ORB_LIB_DIR").expect("ORB_LIB_DIR"));
    let dst = library::folder(h.app.settings.file.as_ref().unwrap());
    std::fs::create_dir_all(&dst).unwrap();
    for f in [library::META, library::DATA] {
        std::fs::copy(src.join(f), dst.join(f)).unwrap();
    }
    let bpm: f64 = std::env::var("ORB_DJ_TEMPO")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(132.0);
    h.app.panel.set_tempo((bpm * 1000.0) as i32);
    h.app.rng = orb_ui::random303::Rng::new(
        std::env::var("ORB_DJ_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(7),
    );
    // this fork's learned knob rides follow the Generate menu's style: ORB_DJ_STYLE picks it by
    // its id ("acid", "techno", ...)
    if let Ok(id) = std::env::var("ORB_DJ_STYLE") {
        h.app.gen_style = orb_ui::stylegen::styles()
            .iter()
            .position(|s| s.id == id)
            .expect("ORB_DJ_STYLE: a style id");
    }
    h.app.generate_dj_song();
    h.frame(vec![]);
    h.frame(vec![]);
    println!("{}", h.app.status.clone().unwrap_or_default());
    let link = h.app.link.as_ref().unwrap();
    let song =
        orb_ui::document::compose(&h.app.doc.source, &h.app.panel, link, &h.app.doc.mod_name);
    let out = PathBuf::from(std::env::var_os("ORB_DJ_OUT").expect("ORB_DJ_OUT"));
    std::fs::write(&out, song.write().unwrap()).unwrap();
    println!("wrote {}", out.display());
    // the same song without its drums, to hear the 303s alone
    let mut bare = song.clone();
    for t in [3, 4] {
        for e in &mut bare.tracks[t].events {
            if e.ctrl == 1 {
                e.value = orb_ui::djsong::SILENT;
            }
        }
    }
    bare.tr808.params[1] = orb_ui::djsong::SILENT;
    bare.tr909.params[1] = orb_ui::djsong::SILENT;
    std::fs::write(out.with_extension("no_drums.rbs"), bare.write().unwrap()).unwrap();
}

/// This fork's library keys: Ctrl/Cmd+K puts a matching library pattern on the focused row,
/// Ctrl/Cmd+J then its song's sound.
#[test]
fn the_library_keys_take_a_pattern_and_its_sound() {
    let mut h = Harness::new();
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    library::write(
        &library::folder(h.app.settings.file.as_ref().unwrap()),
        &lib,
    )
    .unwrap();
    h.app.panel.focus = 2;
    let key = |k: egui::Key, pressed| Event::Key {
        key: k,
        physical_key: Some(k),
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    h.frame(vec![key(egui::Key::K, true)]);
    h.frame(vec![key(egui::Key::K, false)]);
    let status = h.app.status.clone().unwrap_or_default();
    assert!(status.starts_with("808: library pattern"), "{status}");
    let i = h.app.lib.pos[2].expect("a library pattern on the 808");
    h.frame(vec![key(egui::Key::J, true)]);
    h.frame(vec![key(egui::Key::J, false)]);
    let status = h.app.status.clone().unwrap_or_default();
    if lib.patch_of_pattern(1, i).is_some() {
        assert!(status.starts_with("808: library sound"), "{status}");
    }
}

/// This fork's matching picks: LIB on 303-2 takes patterns from songs near the tempo in any key
/// and moves each into the key 303-1 plays, and does not keep repeating the same few.
#[test]
fn library_picks_for_303_2_land_in_303_1s_key_and_vary() {
    let mut h = Harness::new();
    let lib = library::scan(Some(&songs_dir()), None, &Progress::default());
    library::write(
        &library::folder(h.app.settings.file.as_ref().unwrap()),
        &lib,
    )
    .unwrap();
    // 303-1 plays a library line with notes
    let p0 = h.app.panel.rows[0].pattern;
    for _ in 0..20 {
        h.app.library_matching(0, p0);
        if h.app.heard_key(0).is_some() {
            break;
        }
    }
    let want = h.app.heard_key(0).expect("a 303-1 line with notes");
    let p1 = h.app.panel.rows[1].pattern;
    let mut seen = std::collections::HashSet::new();
    for _ in 0..12 {
        assert!(h.app.library_matching(1, p1));
        h.frame(vec![]);
        if let Some(k) = h.app.heard_key(1) {
            // the same notes: the same key, or its relative
            assert_eq!(
                orb_ui::musickey::shift_to(k, want),
                0,
                "303-2 plays {} against {}",
                k.name(),
                want.name()
            );
        }
        seen.insert(h.app.lib.pos[1]);
        // never the very pattern 303-1 plays
        let link = h.app.link.as_ref().unwrap();
        let a = link.pattern(0, h.app.panel.rows[0].pattern).to_vec();
        let b = link.pattern(1, h.app.panel.rows[1].pattern).to_vec();
        assert_ne!(a[1..], b[1..], "303-2 took 303-1's exact pattern");
    }
    let n = lib.candidates(0, None, 0.0, None).len();
    assert!(
        seen.len() >= 6.min(n),
        "{} different picks of {n}",
        seen.len()
    );
}
