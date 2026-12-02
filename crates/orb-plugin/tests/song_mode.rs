//! This fork's Song Mode in the plugin: the loaded song plays as an arrangement (its tracks'
//! knob moves and pattern changes) while the host plays, at the host's position; a start or a
//! jump chases the song's state there; ReBirth's loop is off; a controller the host automates
//! holds against the song's track; leaving the mode goes back to pattern mode.

mod common;

use common::{activate, set, with_song};
use orb_engine::song::Device;
use orb_plugin::core::{Core, HostTransport};
use orb_plugin::instance::{Mode, OrbParams};
use orb_plugin::params::{Target, engine_byte};

/// The 303-1's cutoff as the engine has it.
fn cutoff(core: &Core) -> u8 {
    engine_byte(core.audio().current(), Target::Ctrl(Device::Tb303_1, 3)).unwrap()
}

/// Runs `frames` host frames in buffers of 64 with the host playing from `start_beats` at
/// 120 BPM; `change` is a parameter change `(frame, id, value)`; `check` sees the core after
/// each buffer and the frame it ends at.
fn run(
    p: &OrbParams,
    core: &mut Core,
    start_beats: f64,
    frames: usize,
    change: Option<(usize, &str, i32)>,
    mut check: impl FnMut(&Core, usize),
) {
    let (mut l, mut r) = (vec![0f32; 64], vec![0f32; 64]);
    let mut pos = 0;
    while pos < frames {
        if let Some((at, id, v)) = change
            && at == pos
        {
            set(p, id, v);
        }
        let t = HostTransport {
            playing: true,
            tempo: Some(120.0),
            pos_beats: Some(start_beats + pos as f64 * 120.0 / 60.0 / 44_100.0),
        };
        core.process_with(&mut l, &mut r, &p.values(), &t, &[]);
        pos += 64;
        check(core, pos);
    }
}

/// The cutoffs seen while the host plays two bars of `loop_events_inside` (a cutoff ramp every
/// 4 steps in bars 1 and 2) in `mode`.
fn cutoffs(mode: Mode, change: Option<(usize, &str, i32)>) -> Vec<u8> {
    let p = with_song("loop_events_inside");
    p.set_mode(mode);
    let mut core = activate(&p, 44_100);
    let mut seen = Vec::new();
    // two bars at 120 BPM: 4 s
    run(&p, &mut core, 0.0, 4 * 44_100, change, |c, _| {
        let v = cutoff(c);
        if seen.last() != Some(&v) {
            seen.push(v);
        }
    });
    seen
}

#[test]
fn song_mode_plays_the_songs_knob_moves_and_pattern_mode_does_not() {
    let pattern = cutoffs(Mode::Latch, None);
    assert_eq!(
        pattern.len(),
        1,
        "pattern mode: the cutoff stays, {pattern:?}"
    );
    let song = cutoffs(Mode::Song, None);
    assert!(song.len() >= 4, "song mode: the ramp plays, {song:?}");
}

#[test]
fn a_knob_the_host_automates_holds_against_the_song() {
    // the host sets the cutoff to 100 a quarter second in
    let change = Some((64 * 172, "d1c3", 100));
    let seen = cutoffs(Mode::Song, change);
    assert_eq!(seen.last(), Some(&100), "{seen:?}");
    let after: Vec<u8> = seen.iter().copied().skip_while(|&v| v != 100).collect();
    assert_eq!(after, vec![100], "the ramp no longer moves it: {seen:?}");
}

#[test]
fn a_start_mid_song_chases_and_the_loop_is_off() {
    // loop_chase: events before its loop (bars 4..5) set the cutoff; the host starts at bar 5
    let start = |mode| {
        let p = with_song("loop_chase");
        p.set_mode(mode);
        let mut core = activate(&p, 44_100);
        run(&p, &mut core, 16.0, 64 * 40, None, |_, _| {});
        let g = &core.audio().current().frame.seq.globals;
        (cutoff(&core), g.loop_on, g.song_mode)
    };
    let (pattern_cutoff, _, pattern_mode) = start(Mode::Latch);
    let (song_cutoff, loop_on, song_mode) = start(Mode::Song);
    assert_eq!(pattern_mode, 0, "pattern mode in the engine");
    assert_ne!(song_mode, 0, "song mode in the engine");
    assert_eq!(loop_on, 0, "ReBirth's loop is off in Song Mode");
    assert_ne!(
        song_cutoff, pattern_cutoff,
        "the chase set the song's cutoff"
    );
}

#[test]
fn leaving_song_mode_goes_back_to_pattern_mode() {
    let p = with_song("loop_events_inside");
    p.set_mode(Mode::Song);
    let mut core = activate(&p, 44_100);
    run(&p, &mut core, 0.0, 64 * 40, None, |_, _| {});
    assert_ne!(core.audio().current().frame.seq.globals.song_mode, 0);
    p.set_mode(Mode::Latch);
    run(&p, &mut core, 2.0, 64 * 40, None, |_, _| {});
    assert_eq!(core.audio().current().frame.seq.globals.song_mode, 0);
}
