//! The DJ mix generator (this fork's addition; plan
//! `docs/PLAN_key_tempo_dj_songs_v1.0_2026-12-03.md`, phases 2 and 3, in the fork's project
//! folder). Generate > DJ Mix... makes a new song in song mode, laid out for mixing:
//!
//! 1. Intro: drums alone, 8 or 16 bars, for the DJ to beat-match on: a bass drum on every beat and
//!    a clap on 2 and 4 from the first bar (whatever the pattern's own kick does), then the
//!    pattern's hats over it, then its snare, rim shot and cymbals, then the whole pattern, a fill
//!    at its end.
//! 2. 303-1 fades in (its level from 0 over 8 bars, its cutoff opening over 16).
//! 3. Groove: 303-2 joins (level over 4 bars), the 808 adds percussion.
//! 4. Build-up: 303-1's cutoff rises, the 808 goes, two bars of fill.
//! 5. Break: the bass drum drops out.
//! 6. Main: everything in, a fill every 8 bars.
//! 7. Breakdown: drums down to the hats, 303-1 alone with its filter closing and opening, a two-bar
//!    roll back in.
//! 8. Main again.
//! 9. Outro: 303-2 goes, 303-1 fades out over 8 bars, drums alone 8 bars, then the last 8 bars the
//!    intro's bass drum on every beat and clap on 2 and 4 alone, to mix out on.
//!
//! The drum layers are cut from one full 909 pattern by keeping some of its lanes, so they fit
//! each other; the intro's layers lay them over the beat-match lock (kick on every beat, clap
//! on 2 and 4); a pattern without a bass drum gets four on the floor. The 808 plays only its
//! percussion lanes (toms, rim shot, clap, cowbell). Rows fall silent on pattern D8, kept empty.
//!
//! Polymeter (phase 3): 303-1 can run in 5-bar phrases (four bars of its line, one of its
//! variation) against the drums' 4- and 8-bar phrases, turning around every 20 bars; or its
//! line can be 12, 14 or 15 steps long against the drums' 16, turning around after their least
//! common multiple of steps.
//!
//! Knob rides (this fork's addition): on top of the form's own fades and 303-1 filter sweeps,
//! the mix gets rides learned per style from the knob movements recorded in the collection's
//! songs (Generate menu style, `Style::rides`): cutoff, resonance, env mod, decay and accent,
//! drum knobs, pans, delay sends and the effects, each with the style's chance, length, shape,
//! depth and place in a song. Knob rides: Off, Some (the default) or Lots in the window.
//!
//! [`build`] makes the song from the patterns and the options (the caller picks the patterns;
//! the rides are drawn with the caller's random generator); [`App`](crate::app::App) picks them,
//! from the library or the generator.

use std::collections::BTreeMap;

use crate::random303::Rng;
use crate::stylegen::{Ride, RidePlace, RideShape};

/// Positions are 32nd notes (`rbs::Event::pos`): 32 to the bar.
pub const BAR: u32 = 32;
/// The empty pattern every row falls silent on: D8.
pub const SILENT: u8 = 31;

/// The 909's step columns (`rbs::TR909_COLUMNS`).
pub mod c909 {
    pub const AC: usize = 0;
    pub const BD: usize = 1;
    pub const SD: usize = 2;
    pub const RS: usize = 6;
    pub const CP: usize = 7;
    pub const CH: usize = 8;
    pub const OH: usize = 9;
    pub const CC: usize = 10;
    pub const RC: usize = 11;
}

/// The 808's percussion columns (`rbs::TR808_COLUMNS`): low, mid and hi tom, rim shot, clap,
/// cowbell.
pub const PERC_808: [usize; 6] = [3, 4, 5, 6, 7, 8];

/// The 909's slots.
pub mod slot {
    /// The lock: a bass drum on every beat, a clap on 2 and 4.
    pub const KICK: u8 = 0; // A1
    /// The lock and the pattern's hats.
    pub const KICK_HATS: u8 = 1; // A2
    /// The lock and the pattern's hats, snare, rim shot and cymbals.
    pub const NO_TOMS: u8 = 2; // A3
    pub const FULL: u8 = 3; // A4
    pub const FILL: u8 = 4; // A5
    pub const NO_KICK: u8 = 5; // A6
    pub const HATS: u8 = 6; // A7
    /// 303-1's line and its variation; 303-2's line; the 808's percussion.
    pub const LINE: u8 = 0; // A1
    pub const VARIATION: u8 = 1; // A2
}

/// How 303-1 runs against the drums.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Poly {
    #[default]
    None,
    /// 5-bar phrases (line x4, variation x1) against 4-bar ones.
    Phrase5,
    /// A line of this many steps (12, 14 or 15) against 16.
    Steps(u8),
}

/// How many learned knob rides a DJ mix gets (this fork's addition, [`add_learned_rides`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rides {
    /// Only the form's own fades and filter sweeps.
    Off,
    /// Each control with the style's chance of riding it, once or twice, at most 8 rides.
    #[default]
    Some,
    /// More controls, more often, up to 4 rides each, at most 24.
    Lots,
}

/// The options of Generate > DJ Mix...
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// The intro's bars: 8 or 16.
    pub intro: u32,
    /// The short form: main sections of 16 bars instead of 32, no groove section.
    pub short: bool,
    pub poly: Poly,
    pub rides: Rides,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            intro: 16,
            short: false,
            poly: Poly::None,
            rides: Rides::Some,
        }
    }
}

/// The patterns of a DJ mix, in the link's form (98 bytes a 303, 194 a drum machine).
#[derive(Clone, Debug)]
pub struct Parts {
    pub line: Vec<u8>,
    pub variation: Vec<u8>,
    pub counter: Vec<u8>,
    pub perc808: Vec<u8>,
    pub full909: Vec<u8>,
}

/// The sound the rides start from and go to: the 303s' mixer levels and cutoffs.
#[derive(Clone, Copy, Debug)]
pub struct Sound {
    pub level: [u8; 2],
    pub cutoff: [u8; 2],
    pub level808: u8,
}

/// A section of the song, for the status line and the tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: &'static str,
    pub start: u32,
    pub bars: u32,
}

/// `b` (a drum pattern) with only the columns `keep` (and the accent column).
pub fn keep_lanes(b: &[u8], keep: &[usize]) -> Vec<u8> {
    let mut out = b.to_vec();
    for s in 0..16 {
        for j in 1..12 {
            if !keep.contains(&j) {
                out[2 + 12 * s + j] = 0;
            }
        }
    }
    out
}

fn lane_empty(b: &[u8], j: usize) -> bool {
    (0..16).all(|s| b[2 + 12 * s + j] == 0)
}

fn len_of(b: &[u8]) -> usize {
    usize::from(b[1]).clamp(1, 16)
}

/// `b` with the beat-match lock laid over it: a bass drum on every beat and a clap on the
/// second and fourth (steps 1, 5, 9, 13 and 5, 13 of 16), and no other bass drum, so the kick
/// is even whatever the pattern's own does. Its length becomes 16 and its shuffle goes, so a
/// DJ can lock on to it.
pub fn locked(b: &[u8]) -> Vec<u8> {
    use c909::*;
    let mut out = b.to_vec();
    out[0] = 0;
    out[1] = 16;
    for s in 0..16 {
        let at = 2 + 12 * s;
        out[at + BD] = u8::from(s % 4 == 0);
        if s % 8 == 4 {
            out[at + CP] = 1;
        }
    }
    out
}

/// The 909's layers cut from `full`: the lock (kick on every beat, clap on 2 and 4), the lock
/// with the pattern's hats, the lock with its hats, snare, rim shot and cymbals, full, fill, no
/// kick, hats; a pattern without a bass drum gets one on every beat first.
pub fn layers_909(full: &[u8]) -> [Vec<u8>; 7] {
    use c909::*;
    let mut full = full.to_vec();
    let len = len_of(&full);
    if lane_empty(&full, BD) {
        for s in (0..len).step_by(4) {
            full[2 + 12 * s + BD] = 1;
        }
    }
    let kick = locked(&keep_lanes(&full, &[]));
    let kick_hats = locked(&keep_lanes(&full, &[CH, OH]));
    let no_toms = locked(&keep_lanes(&full, &[CH, OH, SD, RS, CC, RC]));
    let mut fill = full.clone();
    for s in len.saturating_sub(4)..len {
        fill[2 + 12 * s + SD] = 1;
    }
    if len >= 1 {
        fill[2 + 12 * (len - 1) + AC] = 1;
    }
    let mut no_kick = full.clone();
    for s in 0..16 {
        no_kick[2 + 12 * s + BD] = 0;
    }
    let hats = keep_lanes(&full, &[CH, OH, RC]);
    [kick, kick_hats, no_toms, full, fill, no_kick, hats]
}

/// The song's tracks as they are built: events by track (`rbs::TRACK_NAMES`).
#[derive(Default)]
struct Tl {
    tracks: [Vec<rbs::Event>; 9],
}

impl Tl {
    fn ev(&mut self, track: usize, pos: u32, ctrl: u8, value: u8) {
        self.tracks[track].push(rbs::Event { pos, ctrl, value });
    }

    /// Row `row` plays pattern `p` from bar `bar`.
    fn pat(&mut self, row: usize, bar: u32, p: u8) {
        self.ev(row + 1, bar * BAR, 1, p);
    }

    /// Controller `ctrl` of track `track` from `v0` to `v1` over `bars` bars from `bar`, an
    /// event every eighth note.
    fn ride(&mut self, track: usize, ctrl: u8, bar: u32, bars: u32, v0: u8, v1: u8) {
        let steps = (bars * 8).max(1);
        for i in 0..=steps {
            let v =
                f64::from(v0) + (f64::from(v1) - f64::from(v0)) * f64::from(i) / f64::from(steps);
            self.ev(
                track,
                bar * BAR + i * BAR / 8,
                ctrl,
                v.round().clamp(0.0, 127.0) as u8,
            );
        }
    }

    fn sorted(mut self) -> [Vec<rbs::Event>; 9] {
        for t in &mut self.tracks {
            t.sort_by_key(|e| e.pos);
            // one value per controller and position: the last set wins
            let mut seen: BTreeMap<(u32, u8), usize> = BTreeMap::new();
            let mut keep = vec![true; t.len()];
            for (i, e) in t.iter().enumerate() {
                if let Some(j) = seen.insert((e.pos, e.ctrl), i) {
                    keep[j] = false;
                }
            }
            let mut i = 0;
            t.retain(|_| {
                i += 1;
                keep[i - 1]
            });
        }
        self.tracks
    }
}

/// The mixer track's level controller of channel `c` (0 303-1, 1 303-2, 2 808, 3 909).
fn level_ctrl(c: usize) -> u8 {
    6 + 6 * c as u8
}

/// The 303s' cutoff controller on their tracks.
const CUTOFF: u8 = 3;

/// The plan of the song: its sections and its tracks (`rbs::Event`s by track), the last bar.
pub fn arrange(o: &Options, sound: &Sound) -> (Vec<Section>, [Vec<rbs::Event>; 9], u32) {
    let (sections, tl, end) = plan(o, sound);
    (sections, tl.sorted(), end)
}

/// [`arrange`] with the learned rides of a style on top ([`add_learned_rides`]); `base` gives a
/// control's value in the song's sound (`None`: leave it alone).
pub fn arrange_with_rides(
    o: &Options,
    sound: &Sound,
    rides: &[Ride],
    base: &dyn Fn(u8, u8) -> Option<u8>,
    rng: &mut Rng,
) -> (Vec<Section>, [Vec<rbs::Event>; 9], u32) {
    let (sections, mut tl, end) = plan(o, sound);
    add_learned_rides(&mut tl, &sections, o.rides, rides, base, rng);
    (sections, tl.sorted(), end)
}

fn plan(o: &Options, sound: &Sound) -> (Vec<Section>, Tl, u32) {
    use slot::*;
    let mut tl = Tl::default();
    let mut sections = Vec::new();
    let mut bar = 0u32;
    let mut section = |name: &'static str, start: u32, bars: u32| {
        sections.push(Section { name, start, bars });
    };
    let main = if o.short { 16 } else { 32 };
    let [l1, l2] = sound.level;
    let [c1, c2] = sound.cutoff;
    // the drums' 909 over `bars` bars from `at`: `p`, a fill on the last bar of every 8
    let drums = |tl: &mut Tl, at: u32, bars: u32, p: u8| {
        for b in 0..bars {
            let fill = (b + 1) % 8 == 0 || b + 1 == bars;
            tl.pat(3, at + b, if fill && p == FULL { FILL } else { p });
        }
    };
    // 303-1 over `bars` bars from `at`: its line, the variation closing each phrase
    let line = |tl: &mut Tl, at: u32, bars: u32| {
        let phrase = if o.poly == Poly::Phrase5 { 5 } else { 4 };
        for b in 0..bars {
            let var = (b + 1) % phrase == 0;
            tl.pat(0, at + b, if var { VARIATION } else { LINE });
        }
    };

    // the start: the 303s and the 808 silent, their levels down
    for r in 0..3 {
        tl.pat(r, 0, SILENT);
    }
    tl.ev(0, 0, level_ctrl(0), 0);
    tl.ev(0, 0, level_ctrl(1), 0);
    tl.ev(0, 0, level_ctrl(2), sound.level808);
    tl.ev(1, 0, CUTOFF, c1);
    tl.ev(2, 0, CUTOFF, c2);

    // 1. intro: the layers, a quarter of the intro each
    let q = (o.intro / 4).max(1);
    for (k, p) in [KICK, KICK_HATS, NO_TOMS, FULL].into_iter().enumerate() {
        for b in 0..q {
            tl.pat(3, bar + k as u32 * q + b, p);
        }
    }
    tl.pat(3, bar + o.intro - 1, FILL);
    section("Intro (drums)", bar, o.intro);
    bar += o.intro;

    // 2. 303-1 fades in
    line(&mut tl, bar, 16);
    tl.ride(0, level_ctrl(0), bar, 8, 0, l1);
    tl.ride(1, CUTOFF, bar, 16, (f64::from(c1) * 0.35) as u8, c1);
    drums(&mut tl, bar, 16, FULL);
    section("303-1 fades in", bar, 16);
    bar += 16;

    // 3. groove: 303-2 and the 808 join (not in the short form)
    if !o.short {
        line(&mut tl, bar, 16);
        tl.pat(1, bar, LINE);
        tl.ride(0, level_ctrl(1), bar, 4, 0, l2);
        tl.pat(2, bar, LINE);
        drums(&mut tl, bar, 16, FULL);
        section("Groove (303-2, 808 in)", bar, 16);
        bar += 16;
    } else {
        tl.pat(1, bar, LINE);
        tl.ev(0, bar * BAR, level_ctrl(1), l2);
    }

    // 4. build-up: 303-1's cutoff rises, the 808 out, two bars of fill
    line(&mut tl, bar, 8);
    tl.pat(2, bar, SILENT);
    tl.ride(1, CUTOFF, bar, 8, c1, c1.saturating_add(35).min(127));
    for b in 0..8 {
        tl.pat(3, bar + b, if b >= 6 { FILL } else { FULL });
    }
    section("Build-up", bar, 8);
    bar += 8;

    // 5. break: no bass drum
    line(&mut tl, bar, 8);
    tl.ev(1, bar * BAR, CUTOFF, c1);
    drums(&mut tl, bar, 8, NO_KICK);
    section("Break (no bass drum)", bar, 8);
    bar += 8;

    // 6. main
    let main_at = |tl: &mut Tl, at: u32| {
        line(tl, at, main);
        tl.pat(1, at, LINE);
        tl.pat(2, at, LINE);
        tl.ev(0, at * BAR, level_ctrl(1), l2);
        tl.ev(1, at * BAR, CUTOFF, c1);
        drums(tl, at, main, FULL);
    };
    main_at(&mut tl, bar);
    section("Main", bar, main);
    bar += main;

    // 7. breakdown: hats, 303-1 alone with its filter, a roll back in
    let bd = 16;
    line(&mut tl, bar, bd);
    tl.pat(1, bar, SILENT);
    tl.pat(2, bar, SILENT);
    tl.ride(1, CUTOFF, bar, bd - 2, (f64::from(c1) * 0.3) as u8, c1);
    for b in 0..bd {
        tl.pat(3, bar + b, if b + 2 >= bd { FILL } else { HATS });
    }
    section("Breakdown", bar, bd);
    bar += bd;

    // 8. main again
    main_at(&mut tl, bar);
    section("Main again", bar, main);
    bar += main;

    // 9. outro: 303-2 out, 303-1 fades out; drums alone; then the bass drum drops out
    tl.pat(1, bar, SILENT);
    line(&mut tl, bar, 8);
    tl.ride(0, level_ctrl(0), bar, 8, l1, 0);
    drums(&mut tl, bar, 8, FULL);
    tl.pat(0, bar + 8, SILENT);
    tl.pat(2, bar + 8, SILENT);
    drums(&mut tl, bar + 8, 8, FULL);
    for b in 16..24 {
        tl.pat(3, bar + b, KICK);
    }
    section("Outro (303s out, drums, kick and clap to mix out)", bar, 24);
    bar += 24;
    // the end: silence
    tl.pat(3, bar, SILENT);
    (sections, tl, bar)
}

// Learned knob rides (this fork's addition). The style's table (`Style::rides`, learned from the
// recorded automation of the collection's songs) says which controls its songs ride, how often,
// how long, in what shape, how deep and where; each ride here is drawn from it and laid in a
// section of the mix that matches its place:
//
// - buildup: the Build-up, and the last 8 bars of the 303-1 fade-in, the groove and the breakdown,
//   ending on the change (the knob snaps back on the downbeat after it);
// - breakdown: the Break and the Breakdown;
// - intro: the 303-1 fade-in (the drums-only intro stays steady for beat-matching);
// - outro: the outro's first 16 bars (its last 8, the kick and clap lock, stay steady);
// - anywhere: the Groove and the Main sections.
//
// A ride starts from the control's value in the song's sound and comes back to it when it ends.
// Left alone: the mixer levels (the form fades them itself), the 303 Tune knobs (riding them
// changes the key), an effect that is off, a device while it is silent, and 303-1's cutoff where
// the form already sweeps it.

/// Sections whose names [`plan`] gives them, for the rides' places.
const FADE_IN: &str = "303-1 fades in";
const GROOVE: &str = "Groove (303-2, 808 in)";
const BUILD_UP: &str = "Build-up";
const BREAK: &str = "Break (no bass drum)";
const MAIN: &str = "Main";
const BREAKDOWN: &str = "Breakdown";
const MAIN_AGAIN: &str = "Main again";

/// Where a ride of `place` may go: (first bar, bars, whether the ride ends on the window's end).
fn ride_windows(sections: &[Section], place: RidePlace) -> Vec<(u32, u32, bool)> {
    let find = |n: &str| sections.iter().find(|s| s.name == n);
    let last8 = |s: &Section| (s.start + s.bars.saturating_sub(8), s.bars.min(8), true);
    let mut out = Vec::new();
    match place {
        RidePlace::Buildup => {
            out.extend(find(BUILD_UP).map(|s| (s.start, s.bars, true)));
            out.extend(
                [FADE_IN, GROOVE, BREAKDOWN]
                    .into_iter()
                    .filter_map(find)
                    .map(last8),
            );
        }
        RidePlace::Breakdown => {
            out.extend(
                [BREAK, BREAKDOWN]
                    .into_iter()
                    .filter_map(find)
                    .map(|s| (s.start, s.bars, false)),
            );
        }
        RidePlace::Intro => out.extend(find(FADE_IN).map(|s| (s.start, s.bars, false))),
        RidePlace::Outro => {
            out.extend(
                sections
                    .last()
                    .filter(|s| s.name.starts_with("Outro"))
                    .map(|s| (s.start, s.bars.saturating_sub(8), false)),
            );
        }
        RidePlace::Anywhere => {
            out.extend(
                [GROOVE, MAIN, MAIN_AGAIN]
                    .into_iter()
                    .filter_map(find)
                    .map(|s| (s.start, s.bars, false)),
            );
        }
    }
    out.retain(|w| w.1 > 0);
    out
}

/// The 303 Tune controller: never ridden (it would change the key).
const TUNE: u8 = 2;

/// Whether a learned ride may touch `track`'s controller `ctrl` at all.
fn rideable(track: u8, ctrl: u8) -> bool {
    match track {
        0 => (6..=29).contains(&ctrl) && matches!((ctrl - 6) % 6, 1 | 2), // pan, delay send
        1 | 2 => (3..=7).contains(&ctrl),                                 // not the Tune knob
        3 | 4 => ctrl >= 2,
        5..=8 => ctrl >= 1,
        _ => false,
    }
}

/// The pattern row a control's device plays on (`None`: an effect, always there).
fn row_of(track: u8, ctrl: u8) -> Option<usize> {
    match track {
        0 => Some(usize::from(ctrl.saturating_sub(6) / 6)),
        1..=4 => Some(usize::from(track - 1)),
        _ => None,
    }
}

/// Whether row `row` plays a pattern (not the silent one) at bar `bar` in `tl`.
fn plays(tl: &Tl, row: usize, bar: u32) -> bool {
    tl.tracks[row + 1]
        .iter()
        .filter(|e| e.ctrl == 1 && e.pos <= bar * BAR)
        .max_by_key(|e| e.pos)
        .is_some_and(|e| e.value != SILENT)
}

/// The values of a ride of `shape` over `n + 1` points (0..=n) from the control's `base`, moving
/// `depth` steps; a wobble goes up and down every `period` points.
fn ride_values(shape: RideShape, base: u8, depth: u8, n: u32, period: u32) -> Vec<u8> {
    let (b, d) = (i32::from(base), i32::from(depth));
    let room_up = 127 - b;
    let room_down = b;
    let lin = |a: i32, z: i32, i: u32| a + (z - a) * i as i32 / n.max(1) as i32;
    let tri = |a: i32, z: i32, i: u32| {
        // a to z at the middle and back to a
        let half = n.max(2) / 2;
        if i <= half {
            a + (z - a) * i as i32 / half as i32
        } else {
            z + (a - z) * (i - half) as i32 / (n - half).max(1) as i32
        }
    };
    let shape = match shape {
        // turn a ride round when the knob has no room for it
        RideShape::Rise if room_up < d / 2 && room_down > room_up => RideShape::Fall,
        RideShape::Fall if room_down < d / 2 && room_up > room_down => RideShape::Rise,
        RideShape::RiseFall if room_up < d / 2 && room_down > room_up => RideShape::FallRise,
        RideShape::FallRise if room_down < d / 2 && room_up > room_down => RideShape::RiseFall,
        s => s,
    };
    (0..=n)
        .map(|i| {
            let v = match shape {
                RideShape::Rise => lin(b, (b + d).min(127), i),
                RideShape::Fall => lin(b, (b - d).max(0), i),
                RideShape::RiseFall => tri(b, (b + d).min(127), i),
                RideShape::FallRise => tri(b, (b - d).max(0), i),
                RideShape::Wobble => {
                    // a triangle wave around the base (moved inside the knob's range)
                    let c = b.clamp(d / 2, 127 - d / 2);
                    let p = period.max(2);
                    let ph = i % p;
                    let x = if ph < p / 2 {
                        ph as i32 * 2 * d / p as i32
                    } else {
                        (p - ph) as i32 * 2 * d / p as i32
                    };
                    c - d / 2 + x
                }
            };
            v.clamp(0, 127) as u8
        })
        .collect()
}

/// Lays the style's learned rides over the mix's tracks in `tl` (the comment above).
fn add_learned_rides(
    tl: &mut Tl,
    sections: &[Section],
    amount: Rides,
    rides: &[Ride],
    base: &dyn Fn(u8, u8) -> Option<u8>,
    rng: &mut Rng,
) {
    let (cap, chance, most): (usize, fn(f64) -> f64, u32) = match amount {
        Rides::Off => return,
        Rides::Some => (8, |p| p, 2),
        Rides::Lots => (24, |p| (p * 1.6 + 0.1).min(1.0), 4),
    };
    // where each control is already being moved: (track, ctrl) -> [first bar, end bar)
    let mut busy: BTreeMap<(u8, u8), Vec<(u32, u32)>> = BTreeMap::new();
    for s in sections {
        if [FADE_IN, BUILD_UP, BREAKDOWN].contains(&s.name) {
            busy.entry((1, CUTOFF))
                .or_default()
                .push((s.start, s.start + s.bars));
        }
    }
    let mut made = 0;
    for r in rides {
        if made >= cap {
            break;
        }
        let (track, ctrl) = (r.track, r.ctrl);
        if !rideable(track, ctrl) || (matches!(track, 1 | 2) && ctrl == TUNE) {
            continue;
        }
        let Some(b) = base(track, ctrl) else {
            continue;
        };
        if !rng.chance(chance(r.songs)) {
            continue;
        }
        let count = if amount == Rides::Lots {
            r.per_song.clamp(1, most)
        } else {
            1 + u32::from(r.per_song >= 4)
        };
        for _ in 0..count {
            if made >= cap {
                break;
            }
            // a few tries to find a free place in a window of the drawn place
            for _ in 0..6 {
                let place = r.draw_place(rng);
                let wins = ride_windows(sections, place);
                if wins.is_empty() {
                    continue;
                }
                let (ws, wl, at_end) = wins[rng.below(wins.len())];
                let bars = r.draw_bars(rng).min(wl).max(1);
                let start = if at_end {
                    ws + wl - bars
                } else {
                    let align = bars.min(4);
                    ws + align * rng.below(((wl - bars) / align + 1) as usize) as u32
                };
                let end = start + bars;
                if row_of(track, ctrl).is_some_and(|row| !(start..end).all(|x| plays(tl, row, x))) {
                    continue;
                }
                let spans = busy.entry((track, ctrl)).or_default();
                if spans.iter().any(|&(a, z)| start < z && a < end) {
                    continue;
                }
                spans.push((start, end));
                let shape = r.draw_shape(rng);
                let depth = r.draw_depth(rng);
                // points every eighth note; a wobble's every sixteenth
                let step = if shape == RideShape::Wobble { 2 } else { 4 };
                let n = bars * BAR / step;
                let period = (r.draw_period(rng) / step).max(2);
                let t = usize::from(track);
                for (i, v) in ride_values(shape, b, depth, n, period)
                    .into_iter()
                    .enumerate()
                {
                    tl.ev(t, start * BAR + i as u32 * step, ctrl, v);
                }
                // back to the sound's value on the downbeat after the ride
                tl.ev(t, end * BAR, ctrl, b);
                made += 1;
                break;
            }
        }
    }
}

/// The value of `track`'s controller `ctrl` in `song`'s sound, for a learned ride to start from
/// and come back to; `None` for a control no ride should touch (an effect that is off or not
/// routed, a switch, the 303 Tune knob, a mixer level).
pub fn knob_base(song: &rbs::Song, track: u8, ctrl: u8) -> Option<u8> {
    if !rideable(track, ctrl) {
        return None;
    }
    let ch = &song.mixer.channels;
    let get = |p: &rbs::Params| p.values.get(usize::from(ctrl)).copied();
    let on = |p: &rbs::Params| p.values.first().is_some_and(|&v| v != 0);
    let v = match track {
        0 => {
            let c = &ch[usize::from((ctrl - 6) / 6)];
            match (ctrl - 6) % 6 {
                1 => Some(c.pan),
                2 if on(&song.delay) => Some(c.delay_send),
                _ => None,
            }
        }
        1 | 2 => song.tb303[usize::from(track - 1)]
            .params
            .get(usize::from(ctrl))
            .copied(),
        3 => song.tr808.params.get(usize::from(ctrl)).copied(),
        4 => song.tr909.params.get(usize::from(ctrl)).copied(),
        5 if on(&song.delay) && ch.iter().any(|c| c.delay_send > 0) => get(&song.delay),
        6 if on(&song.dist) && ch.iter().any(|c| c.dist != 0) => get(&song.dist),
        7 if on(&song.pcf) && song.mixer.pcf_id != 0 => get(&song.pcf),
        8 if on(&song.comp) && song.mixer.comp_id != 0 => get(&song.comp),
        _ => None,
    };
    v.map(|v| v.min(127))
}

/// `song` with the DJ mix's patterns, tracks and song mode: every pattern of the four rows
/// replaced (the slots used, the rest empty), the effects' tracks emptied. The sound (knobs,
/// mixer, effects) stays as `song` has it. `rides` is the style's learned rides table
/// (`Style::rides`), laid on top as `o.rides` asks, drawn with `rng`.
pub fn build(
    song: &mut rbs::Song,
    parts: &Parts,
    o: &Options,
    sound: &Sound,
    rides: &[Ride],
    rng: &mut Rng,
) -> Vec<Section> {
    let mut line = parts.line.clone();
    let mut variation = parts.variation.clone();
    if let Poly::Steps(n) = o.poly {
        line[1] = n.clamp(1, 16);
        variation[1] = n.clamp(1, 16);
    }
    let empty303 = crate::link::emptied_pattern(0, &line);
    let mut empty303 = empty303;
    empty303[1] = 16;
    empty303[0] = 0;
    let mut empty_drum = vec![0u8; 194];
    empty_drum[1] = 16;
    let layers = layers_909(&parts.full909);

    let mut rows: [Vec<Vec<u8>>; 4] = [
        vec![empty303.clone(); 32],
        vec![empty303.clone(); 32],
        vec![empty_drum.clone(); 32],
        vec![empty_drum.clone(); 32],
    ];
    rows[0][slot::LINE as usize] = line;
    rows[0][slot::VARIATION as usize] = variation;
    rows[1][slot::LINE as usize] = parts.counter.clone();
    rows[2][slot::LINE as usize] = keep_lanes(&parts.perc808, &PERC_808);
    for (k, l) in layers.into_iter().enumerate() {
        rows[3][k] = l;
    }
    for (r, pats) in rows.iter().enumerate() {
        for (p, b) in pats.iter().enumerate() {
            put_pattern(song, r, p, b);
        }
    }
    let base = |t: u8, c: u8| knob_base(song, t, c);
    let (sections, tracks, end) = arrange_with_rides(o, sound, rides, &base, rng);
    for (t, events) in tracks.into_iter().enumerate() {
        song.tracks[t].events = events;
    }
    song.glob.song_mode = 1;
    song.glob.loop_on = 0;
    song.glob.loop_start = 0;
    song.glob.loop_end = end * 768;
    // the devices' selected patterns at the start (pattern mode shows them)
    song.tb303[0].params[1] = SILENT;
    song.tb303[1].params[1] = SILENT;
    song.tr808.params[1] = SILENT;
    song.tr909.params[1] = slot::KICK;
    sections
}

/// Writes `b` (the link's form) as pattern `p` of row `r` of `song`.
pub fn put_pattern(song: &mut rbs::Song, r: usize, p: usize, b: &[u8]) {
    if r < 2 {
        let pat = &mut song.tb303[r].patterns[p];
        pat.shuffle = b[0];
        pat.length = b[1];
        for (i, st) in pat.steps.iter_mut().enumerate() {
            let x = &b[2 + 6 * i..8 + 6 * i];
            (st.note, st.slide, st.accent) = (x[0], x[1], x[2]);
            (st.up, st.down, st.rest) = (x[3], x[4], x[5]);
        }
    } else {
        let drums = if r == 2 {
            &mut song.tr808
        } else {
            &mut song.tr909
        };
        let pat = &mut drums.patterns[p];
        pat.shuffle = b[0];
        pat.length = b[1];
        for (i, st) in pat.steps.iter_mut().enumerate() {
            st.copy_from_slice(&b[2 + 12 * i..14 + 12 * i]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound() -> Sound {
        Sound {
            level: [100, 90],
            cutoff: [60, 50],
            level808: 80,
        }
    }

    /// The pattern row `row` plays at bar `bar` (the last select at or before it).
    fn at(tracks: &[Vec<rbs::Event>; 9], row: usize, bar: u32) -> Option<u8> {
        tracks[row + 1]
            .iter()
            .filter(|e| e.ctrl == 1 && e.pos <= bar * BAR)
            .last()
            .map(|e| e.value)
    }

    #[test]
    fn the_form_starts_and_ends_on_kick_and_clap() {
        let (sections, tracks, end) = arrange(&Options::default(), &sound());
        assert_eq!(sections[0].bars, 16);
        assert_eq!(end, 16 + 16 + 16 + 8 + 8 + 32 + 16 + 32 + 24);
        // the intro: drums alone, kick first, the 303s silent
        assert_eq!(at(&tracks, 3, 0), Some(slot::KICK));
        assert_eq!(at(&tracks, 3, 4), Some(slot::KICK_HATS));
        assert_eq!(at(&tracks, 3, 12), Some(slot::FULL));
        assert_eq!(at(&tracks, 0, 10), Some(SILENT));
        // 303-1 comes in after the intro, its level from 0
        assert_eq!(at(&tracks, 0, 16), Some(slot::LINE));
        let lv: Vec<&rbs::Event> = tracks[0]
            .iter()
            .filter(|e| e.ctrl == level_ctrl(0))
            .collect();
        assert_eq!(lv[0].value, 0);
        assert!(lv.iter().any(|e| e.value == 100));
        // the last 8 bars: the lock alone, 303s silent; then silence
        assert_eq!(at(&tracks, 3, end - 4), Some(slot::KICK));
        assert_eq!(at(&tracks, 0, end - 4), Some(SILENT));
        assert_eq!(at(&tracks, 3, end), Some(SILENT));
        for t in &tracks {
            assert!(t.windows(2).all(|w| w[0].pos <= w[1].pos));
        }
    }

    #[test]
    fn five_bar_phrases_turn_around_against_four() {
        let o = Options {
            poly: Poly::Phrase5,
            ..Options::default()
        };
        let (sections, tracks, _) = arrange(&o, &sound());
        let main = sections.iter().find(|s| s.name == "Main").unwrap();
        let vars: Vec<u32> = (0..main.bars)
            .filter(|b| at(&tracks, 0, main.start + b) == Some(slot::VARIATION))
            .collect();
        assert_eq!(vars, vec![4, 9, 14, 19, 24, 29]);
    }

    #[test]
    fn the_layers_fit_and_a_missing_kick_is_added() {
        let mut full = vec![0u8; 194];
        full[1] = 16;
        // hats on every other step, a snare on 5 and 13
        for s in (0..16).step_by(2) {
            full[2 + 12 * s + c909::CH] = 1;
        }
        full[2 + 12 * 4 + c909::SD] = 1;
        full[2 + 12 * 12 + c909::SD] = 1;
        let l = layers_909(&full);
        assert!(!lane_empty(&l[0], c909::BD));
        assert!(lane_empty(&l[0], c909::CH));
        // the lock: kick on every beat, clap on 2 and 4, nothing else, 16 steps, no shuffle
        for layer in &l[..3] {
            let hits = |j: usize| -> Vec<usize> {
                (0..16).filter(|&s| layer[2 + 12 * s + j] != 0).collect()
            };
            assert_eq!(hits(c909::BD), vec![0, 4, 8, 12]);
            assert_eq!(hits(c909::CP), vec![4, 12]);
            assert_eq!(&layer[..2], &[0, 16]);
        }
        assert!(!lane_empty(&l[1], c909::CH));
        assert!(lane_empty(&l[1], c909::SD));
        assert!(lane_empty(&l[5], c909::BD));
        assert!(!lane_empty(&l[5], c909::SD));
        assert!(lane_empty(&l[6], c909::BD));
        assert_eq!(l[3][2 + c909::BD], 1);
    }

    /// A sound for the learned rides: every knob at 64, every effect on and routed.
    fn base_all(track: u8, ctrl: u8) -> Option<u8> {
        rideable(track, ctrl).then_some(64)
    }

    /// The events the learned rides add: those not in the plain arrangement.
    fn learned(o: &Options, style: &str, seed: u64) -> Vec<(usize, rbs::Event)> {
        let st = crate::stylegen::styles()
            .iter()
            .find(|s| s.id == style)
            .unwrap();
        let (_, plain, _) = arrange(o, &sound());
        let (_, with, _) =
            arrange_with_rides(o, &sound(), &st.rides, &base_all, &mut Rng::new(seed));
        let mut out = Vec::new();
        for (t, evs) in with.iter().enumerate() {
            for e in evs {
                if !plain[t].contains(e) {
                    out.push((t, e.clone()));
                }
            }
        }
        out
    }

    #[test]
    fn learned_rides_appear_in_range_and_never_on_the_tune_knobs() {
        let st = crate::stylegen::styles()
            .iter()
            .find(|s| s.id == "acid")
            .unwrap();
        assert!(st.rides.len() > 10, "acid has a rides table");
        assert_eq!(st.rides[0].name, "303-1.cutoff");
        for amount in [Rides::Some, Rides::Lots] {
            let o = Options {
                rides: amount,
                ..Options::default()
            };
            let mut controls = std::collections::BTreeSet::new();
            for seed in 0..8 {
                let evs = learned(&o, "acid", seed);
                assert!(!evs.is_empty(), "{amount:?}, seed {seed}: no rides");
                for (t, e) in &evs {
                    assert!(e.value <= 127, "{t} {e:?}");
                    assert!(
                        !(matches!(t, 1 | 2) && e.ctrl == TUNE),
                        "the tune knob ridden"
                    );
                    assert!(*t != 0 || (e.ctrl - 6) % 6 != 0, "a mixer level ridden");
                    controls.insert((*t, e.ctrl));
                }
            }
            assert!(controls.len() >= 4, "{amount:?}: {controls:?}");
        }
        // the beat-match zones stay steady: nothing learned in the intro or the last 8 bars
        let o = Options {
            rides: Rides::Lots,
            ..Options::default()
        };
        let (_, _, end) = arrange(&o, &sound());
        for seed in 0..8 {
            for (_, e) in learned(&o, "acid", seed) {
                assert!(e.pos >= o.intro * BAR && e.pos <= (end - 8) * BAR, "{e:?}");
            }
        }
        // the same seed, the same rides; lots gives more than some
        assert_eq!(
            learned(&Options::default(), "acid", 3),
            learned(&Options::default(), "acid", 3)
        );
        let n = |r: Rides| -> usize {
            (0..8)
                .map(|s| {
                    learned(
                        &Options {
                            rides: r,
                            ..Options::default()
                        },
                        "techno",
                        s,
                    )
                    .len()
                })
                .sum()
        };
        assert!(n(Rides::Lots) > n(Rides::Some));
    }

    #[test]
    fn no_learned_rides_with_off_or_without_a_table() {
        let o = Options {
            rides: Rides::Off,
            ..Options::default()
        };
        for seed in 0..4 {
            assert!(learned(&o, "acid", seed).is_empty());
        }
        let (_, plain, _) = arrange(&Options::default(), &sound());
        let (_, with, _) = arrange_with_rides(
            &Options::default(),
            &sound(),
            &[],
            &base_all,
            &mut Rng::new(1),
        );
        assert_eq!(plain, with);
        // a control the sound leaves alone (an effect that is off) gets nothing
        let none = |_: u8, _: u8| None;
        let st = &crate::stylegen::styles()[0];
        let (_, with, _) = arrange_with_rides(
            &Options::default(),
            &sound(),
            &st.rides,
            &none,
            &mut Rng::new(1),
        );
        assert_eq!(plain, with);
    }

    #[test]
    fn ride_shapes_start_from_the_base_and_stay_in_range() {
        for shape in RideShape::ALL {
            for base in [0u8, 20, 64, 120, 127] {
                let v = ride_values(shape, base, 60, 64, 8);
                assert_eq!(v.len(), 65);
                assert!(v.iter().all(|&x| x <= 127));
                let (lo, hi) = (*v.iter().min().unwrap(), *v.iter().max().unwrap());
                assert!(hi - lo >= 30, "{shape:?} from {base}: {lo}..{hi}");
                if shape != RideShape::Wobble {
                    assert_eq!(v[0], base, "{shape:?}");
                }
            }
        }
        let rise = ride_values(RideShape::Rise, 40, 50, 16, 8);
        assert_eq!((rise[0], rise[16]), (40, 90));
        assert!(rise.windows(2).all(|w| w[0] <= w[1]));
        let rf = ride_values(RideShape::RiseFall, 40, 50, 16, 8);
        assert_eq!((rf[0], rf[8], rf[16]), (40, 90, 40));
    }

    #[test]
    fn knob_base_leaves_off_effects_switches_and_tune_alone() {
        let mut song = rbs::Song::empty();
        song.tb303[0].params[3] = 77;
        assert_eq!(knob_base(&song, 1, 3), Some(77));
        assert_eq!(knob_base(&song, 1, TUNE), None);
        assert_eq!(knob_base(&song, 1, 8), None); // waveform switch
        assert_eq!(knob_base(&song, 0, 6), None); // 303-1 level
        assert_eq!(knob_base(&song, 0, 9), None); // 303-1 distortion switch
        song.mixer.pcf_id = 0;
        assert_eq!(knob_base(&song, 7, 1), None);
        song.mixer.pcf_id = 1;
        song.pcf.values[0] = 1;
        song.pcf.values[1] = 50;
        assert_eq!(knob_base(&song, 7, 1), Some(50));
    }

    #[test]
    fn a_built_song_writes_and_reads_back() {
        let mut song = rbs::Song::empty();
        let mut line = vec![0u8; 98];
        line[1] = 16;
        for s in 0..16 {
            line[2 + 6 * s] = (s % 5) as u8;
        }
        let mut full = vec![0u8; 194];
        full[1] = 16;
        let parts = Parts {
            line: line.clone(),
            variation: line.clone(),
            counter: line,
            perc808: full.clone(),
            full909: full,
        };
        let o = Options {
            poly: Poly::Steps(15),
            ..Options::default()
        };
        let sections = build(&mut song, &parts, &o, &sound(), &[], &mut Rng::new(1));
        assert_eq!(sections.len(), 9);
        assert_eq!(song.tb303[0].patterns[0].length, 15);
        let bytes = song.write().unwrap();
        let back = rbs::Song::parse(&bytes).unwrap();
        assert_eq!(back.glob.song_mode, 1);
        assert_eq!(back.tracks[4].events, song.tracks[4].events);
        orb_engine::load::convert(&back).expect("the engine loads it");
    }
}

/// Where a DJ mix's patterns come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Source {
    /// The pattern library: songs near the current tempo, the 303s in one key.
    #[default]
    Library,
    /// The generator, in the Generate menu's style.
    Generated,
}

/// Generate > DJ Mix...: the window and its choices, and a song waiting for the question
/// about unsaved changes.
#[derive(Default)]
pub struct State {
    pub window: bool,
    pub options: Options,
    pub source303: Source,
    pub drums: Source,
    pub(crate) pending: Option<crate::session::Opened>,
    pub(crate) status: Option<String>,
}

use crate::app::App;

impl App {
    /// The patterns of a DJ mix: from the library (when it has them) or the generator.
    pub fn dj_parts(&mut self) -> Parts {
        let style = &crate::stylegen::styles()[self.gen_style];
        let tempo = Some(self.panel.transport.tempo.max(1) as u32);
        self.library_load_now();
        let lib = self.lib.lib.clone();
        let tunes = [
            crate::musickey::tune_semis(self.tune_of(0)),
            crate::musickey::tune_semis(self.tune_of(1)),
        ];
        let mut parts = Parts {
            line: Vec::new(),
            variation: Vec::new(),
            counter: Vec::new(),
            perc808: Vec::new(),
            full909: Vec::new(),
        };
        match (&lib, self.dj.source303) {
            (Some(l), Source::Library) if l.patterns[0].count() > 0 => {
                let i = l.pick_matching(0, tempo, None, &mut self.rng).unwrap_or(0);
                let written = l.pattern_key(i);
                let heard = written.map(|k| k.moved(tunes[0]));
                let j = l
                    .pick_matching(0, tempo, written, &mut self.rng)
                    .unwrap_or(i);
                let k = l
                    .pick_matching(0, tempo, heard.map(|h| h.moved(-tunes[1])), &mut self.rng)
                    .unwrap_or(i);
                parts.line = l.patterns[0].get(i).to_vec();
                parts.variation = l.patterns[0].get(j).to_vec();
                parts.counter = l.patterns[0].get(k).to_vec();
            }
            _ => {
                parts.line = crate::menu::gen_row(style, 0, false, &mut self.rng);
                parts.variation = crate::menu::gen_row(style, 0, false, &mut self.rng);
                parts.counter = crate::menu::gen_row(style, 1, false, &mut self.rng);
            }
        }
        match (&lib, self.dj.drums) {
            (Some(l), Source::Library) if l.patterns[2].count() > 0 => {
                let i = l.pick_matching(2, tempo, None, &mut self.rng).unwrap_or(0);
                parts.full909 = l.patterns[2].get(i).to_vec();
                // an 808 pattern with some percussion in it (a few tries)
                parts.perc808 = vec![0; 194];
                parts.perc808[1] = 16;
                for _ in 0..12 {
                    if let Some(j) = l.pick_matching(1, tempo, None, &mut self.rng) {
                        let b = l.patterns[1].get(j);
                        if !crate::link::is_empty_pattern(2, &keep_lanes(b, &PERC_808)) {
                            parts.perc808 = b.to_vec();
                            break;
                        }
                    }
                }
            }
            _ => {
                parts.full909 = crate::menu::gen_row(style, 3, false, &mut self.rng);
                parts.perc808 = crate::menu::gen_row(style, 2, false, &mut self.rng);
            }
        }
        parts
    }

    /// Generate > DJ Mix...: the Generate button. Builds the song from the open one's sound
    /// and tempo and opens it (Untitled, modified); with unsaved changes it asks first.
    pub fn generate_dj_song(&mut self) {
        let Some(link) = &self.link else {
            return;
        };
        let mut song =
            crate::document::compose(&self.doc.source, &self.panel, link, &self.doc.mod_name);
        let parts = self.dj_parts();
        let v = |app: &App, id: &str, d: u8| app.panel.value(id).unwrap_or(d);
        let sound = Sound {
            level: [v(self, "mixer1.level", 100), v(self, "mixer2.level", 100)],
            cutoff: [v(self, "tb303_1.cutoff", 64), v(self, "tb303_2.cutoff", 64)],
            level808: v(self, "mixer3.level", 100),
        };
        let rides = &crate::stylegen::styles()[self.gen_style].rides;
        let sections = build(
            &mut song,
            &parts,
            &self.dj.options,
            &sound,
            rides,
            &mut self.rng,
        );
        let bytes = match song.write() {
            Ok(b) => b,
            Err(e) => {
                self.fail(format!("Generator: {e:?}"));
                return;
            }
        };
        let opened = match crate::session::open_bytes(&bytes, "Generator") {
            Ok(o) => o,
            Err(e) => {
                self.fail(format!("Generator: {e}"));
                return;
            }
        };
        let bars: u32 = sections.iter().map(|s| s.bars).sum();
        let key = crate::musickey::pattern_key(&parts.line)
            .map(|k| k.moved(crate::musickey::tune_semis(self.tune_of(0))))
            .map_or(String::new(), |k| format!(", {}", k.name()));
        self.dj.pending = Some(opened);
        self.dj.status = Some(format!(
            "Generator: {bars} bars at {:.0} BPM{key} (song mode)",
            self.panel.transport.tempo as f64 / 1000.0
        ));
        if self.asks_to_save() {
            self.prompt = Some(crate::menu::Then::DjSong);
        } else {
            self.dj_open_pending();
        }
    }

    /// Opens the DJ mix made last (after the question about unsaved changes).
    pub(crate) fn dj_open_pending(&mut self) {
        if let Some(opened) = self.dj.pending.take() {
            self.adopt_untitled(opened);
            self.doc.modified = true;
            self.dj.window = false;
            if let Some(s) = self.dj.status.take() {
                self.status = Some(s);
            }
        }
    }

    /// Generate > DJ Mix...: the window.
    pub(crate) fn dj_window_ui(&mut self, ctx: &egui::Context) {
        if !self.dj.window {
            return;
        }
        let mut open = true;
        let mut go = false;
        let style = crate::stylegen::styles()[self.gen_style].name.clone();
        let bpm = self.panel.transport.tempo as f64 / 1000.0;
        let has_lib = self.lib.lib.is_some()
            || self
                .library_folder()
                .is_some_and(|d| d.join(crate::library::META).exists());
        let st = &mut self.dj;
        egui::Window::new("Generator")
            .id(egui::Id::unique("orb dj song window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "A new song in song mode at {bpm:.0} BPM with the open song's sound (knobs, \
                     mixer, effects): drums build up alone, the 303s fade in, build-up, break, \
                     breakdown, then the 303s go, the drums play alone and the bass drum drops \
                     out. Phrases of 8 and 16 bars for mixing."
                ));
                ui.separator();
                egui::Grid::new("orb dj grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("303 lines:");
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(has_lib, |ui| {
                                ui.radio_value(
                                    &mut st.source303,
                                    Source::Library,
                                    "Library (same key, close tempo)",
                                );
                            });
                            ui.radio_value(
                                &mut st.source303,
                                Source::Generated,
                                format!("Generated ({style})"),
                            );
                        });
                        ui.end_row();
                        ui.label("Drums:");
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(has_lib, |ui| {
                                ui.radio_value(
                                    &mut st.drums,
                                    Source::Library,
                                    "Library (close tempo)",
                                );
                            });
                            ui.radio_value(
                                &mut st.drums,
                                Source::Generated,
                                format!("Generated ({style})"),
                            );
                        });
                        ui.end_row();
                        ui.label("Intro:");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.options.intro, 8, "8 bars");
                            ui.radio_value(&mut st.options.intro, 16, "16 bars");
                        });
                        ui.end_row();
                        ui.label("Length:");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.options.short, false, "Full (32-bar mains)");
                            ui.radio_value(&mut st.options.short, true, "Short (16-bar mains)");
                        });
                        ui.end_row();
                        ui.label("Polymeter:");
                        ui.vertical(|ui| {
                            ui.radio_value(&mut st.options.poly, Poly::None, "None");
                            ui.radio_value(
                                &mut st.options.poly,
                                Poly::Phrase5,
                                "303-1 in 5-bar phrases against 4 (turns around every 20 bars)",
                            );
                            for n in [15u8, 14, 12] {
                                ui.radio_value(
                                    &mut st.options.poly,
                                    Poly::Steps(n),
                                    format!("303-1 line of {n} steps against 16"),
                                );
                            }
                        });
                        ui.end_row();
                        ui.label("Knob rides:").on_hover_text(format!(
                            "Filter sweeps, resonance and env mod rides, drum knob, pan and \
                                 effect rides the way {style} songs in the collection ride them, \
                                 on top of the mix's own fades."
                        ));
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut st.options.rides, Rides::Off, "Off");
                            ui.radio_value(&mut st.options.rides, Rides::Some, "Some");
                            ui.radio_value(&mut st.options.rides, Rides::Lots, "Lots");
                        });
                        ui.end_row();
                    });
                if !has_lib {
                    ui.label("No pattern library yet: Options > Pattern Library... to scan.");
                }
                ui.separator();
                if ui.button("Generate Song").clicked() {
                    go = true;
                }
            });
        if !has_lib {
            self.dj.source303 = Source::Generated;
            self.dj.drums = Source::Generated;
        }
        if go {
            self.generate_dj_song();
        }
        if !open {
            self.dj.window = false;
        }
    }
}
