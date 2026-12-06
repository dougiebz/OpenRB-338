//! The Generate menu (this fork's addition): new patterns in the style of what ReBirth users
//! made, drawn from statistics of the public song collection (github.com/pingw33n/rb-songs) and
//! the mods' demo songs.
//!
//! `gen_styles.json` holds only statistics per style (tempo, shuffle, per-step hit and note
//! chances, scales, intervals, knob ranges, drum fingerprints); no song, pattern or name from
//! the collection. It is written by the fork's analysis tools outside this repository.
//!
//! A 303 line: a length, a note density and accent and slide rates drawn from the style's
//! ranges; each step a note with the style's chance for that step, scaled to the density; the
//! notes a walk over the style's intervals inside a scale and key it uses, in a range drawn
//! from its own; accent and slide on a note with the style's per-step chances (a slide only
//! into a note). A drum pattern: each instrument plays with the style's chance; its steps with
//! the style's chance per step given that it plays; then the style's fingerprints by their
//! shares (the kick: four on the floor, broken or none; the backbeat on 2 and 4; open hats on
//! the offbeats; 16th hats). On the TR-909 a hit is high with the style's loud share and a flam
//! with its lane's flam share, and the closed hat gives way to the open hat on a step.
//!
//! A generated pattern may equal one somebody made: common patterns (four kicks to the bar)
//! are common for a reason, and nothing is thrown away for it.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::random303::Rng;

/// The bytes of a 303 pattern and a drum pattern (`docs/RBS42.txt`).
pub const BYTES_303: usize = 98;
pub const BYTES_DRUM: usize = 194;

/// The step bytes of the drum machines, the accent first (RBS order).
pub const LANES_808: [&str; 12] = [
    "ac", "bd", "sd", "lt", "mt", "ht", "rs", "cp", "cb", "cy", "oh", "ch",
];
pub const LANES_909: [&str; 12] = [
    "ac", "bd", "sd", "lt", "mt", "ht", "rs", "cp", "ch", "oh", "cc", "rc",
];

/// The drum lanes that may play on most steps (the rest are colors, kept sparser).
const CORE: [&str; 5] = ["bd", "sd", "cp", "ch", "oh"];

/// The scales of the analysis, as semitones above the key note.
const SCALES: [(&str, &[i32]); 8] = [
    ("minor_pentatonic", &[0, 3, 5, 7, 10]),
    ("natural_minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("harmonic_minor", &[0, 2, 3, 5, 7, 8, 11]),
    ("major", &[0, 2, 4, 5, 7, 9, 11]),
    ("mixolydian", &[0, 2, 4, 5, 7, 9, 10]),
    ("blues", &[0, 3, 5, 6, 7, 10]),
];

/// Quantiles as (probability, value), probability rising from 0 to 1.
type Quantiles = Vec<(f64, f64)>;

#[derive(Debug, Deserialize)]
struct Table {
    styles: Vec<Style>,
}

/// One style's statistics.
#[derive(Debug, Deserialize)]
pub struct Style {
    pub id: String,
    /// The name in the Generate menu.
    pub name: String,
    /// How many songs the statistics come from.
    pub songs: u32,
    /// Fewer songs than the analysis trusts (shown as such in the menu).
    pub thin: bool,
    tempo: Quantiles,
    shuffle_songs: f64,
    shuffle_amount: Quantiles,
    shuffle_pattern_share: f64,
    tb303: [Tb303; 2],
    knobs303: [Knobs303; 2],
    tr808: Drum,
    tr909: Drum,
    /// The drum machines' knobs at the start of a song, by control id.
    knobs808: HashMap<String, Quantiles>,
    knobs909: HashMap<String, Quantiles>,
    fx: Fx,
    /// How the style's songs ride their knobs in song mode, the most ridden control first
    /// (this fork's addition; empty in a table written before the rides were learned).
    #[serde(default)]
    pub rides: Vec<Ride>,
}

/// One control's learned knob rides in a style: statistics of the recorded automation of the
/// style's songs (the analysis tools' `rides.py` has the method). The fixed-length lists are
/// shares in the order of [`RIDE_BARS`], [`RideShape::ALL`], [`RIDE_PERIODS`] and
/// [`RidePlace::ALL`].
#[derive(Clone, Debug, Deserialize)]
pub struct Ride {
    /// The control, for people reading the table: "303-1.cutoff", "909.snare_level", ...
    pub name: String,
    /// The song track (`rbs::TRACK_NAMES` index) and its controller id.
    pub track: u8,
    pub ctrl: u8,
    /// The share of the style's songs that ride it at least once.
    pub songs: f64,
    /// How many times a song that rides it does (the median).
    pub per_song: u32,
    pub bars: Vec<f64>,
    pub shape: Vec<f64>,
    pub period: Vec<f64>,
    /// How far a ride moves the knob, as a fraction of 0..127.
    pub depth: Quantiles,
    pub place: Vec<f64>,
}

/// A ride's length in bars, by [`Ride::bars`].
pub const RIDE_BARS: [u32; 5] = [1, 2, 4, 8, 16];
/// A wobble's period in 32nd notes, by [`Ride::period`].
pub const RIDE_PERIODS: [u32; 4] = [8, 16, 32, 64];

/// The shape of a ride.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RideShape {
    Rise,
    Fall,
    RiseFall,
    FallRise,
    /// Up and down again and again, every period.
    Wobble,
}

impl RideShape {
    pub const ALL: [Self; 5] = [
        Self::Rise,
        Self::Fall,
        Self::RiseFall,
        Self::FallRise,
        Self::Wobble,
    ];
}

/// Where in a song a ride happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RidePlace {
    /// Into a change: more devices play, or patterns change, just after it ends.
    Buildup,
    /// While fewer devices play than usual.
    Breakdown,
    Intro,
    Outro,
    Anywhere,
}

impl RidePlace {
    pub const ALL: [Self; 5] = [
        Self::Buildup,
        Self::Breakdown,
        Self::Intro,
        Self::Outro,
        Self::Anywhere,
    ];
}

impl Ride {
    /// A length in bars drawn by the style's shares.
    pub fn draw_bars(&self, rng: &mut Rng) -> u32 {
        pick(&zip(&RIDE_BARS, &self.bars), rng).unwrap_or(4)
    }

    pub fn draw_shape(&self, rng: &mut Rng) -> RideShape {
        pick(&zip(&RideShape::ALL, &self.shape), rng).unwrap_or(RideShape::Rise)
    }

    /// A wobble's period in 32nds (a bar when the style has no wobbles of it).
    pub fn draw_period(&self, rng: &mut Rng) -> u32 {
        pick(&zip(&RIDE_PERIODS, &self.period), rng).unwrap_or(32)
    }

    pub fn draw_place(&self, rng: &mut Rng) -> RidePlace {
        pick(&zip(&RidePlace::ALL, &self.place), rng).unwrap_or(RidePlace::Anywhere)
    }

    /// A depth in knob steps (6..=127), between the style's 10th and 90th percentiles.
    pub fn draw_depth(&self, rng: &mut Rng) -> u8 {
        let d = draw(&self.depth, rng, 0.1, 0.9);
        (d * 127.0).round().clamp(6.0, 127.0) as u8
    }
}

/// `keys` paired with `weights` (missing weights are 0).
fn zip<T: Copy>(keys: &[T], weights: &[f64]) -> Vec<(T, f64)> {
    keys.iter()
        .enumerate()
        .map(|(i, k)| (*k, weights.get(i).copied().unwrap_or(0.0)))
        .collect()
}

/// The mixer and the effects in pattern mode.
#[derive(Debug, Deserialize)]
struct Fx {
    delay_on: f64,
    delay_steps: Vec<(i32, f64)>,
    delay_triplet: f64,
    delay_feedback: Quantiles,
    dist_on: f64,
    dist_amount: Quantiles,
    /// Where the PCF and the compressor sit: "off", "master" (the compressor only) or a row.
    pcf: Vec<(String, f64)>,
    pcf_pattern: Vec<(i32, f64)>,
    comp: Vec<(String, f64)>,
    /// Per channel (303-1, 303-2, 808, 909): the level, the delay send, the distortion send.
    level: [Quantiles; 4],
    delay_send: [Quantiles; 4],
    dist_send: [f64; 4],
}

/// The mixer channel of a row name of the analysis ("303-1" .. "909").
fn channel_of(name: &str) -> Option<u8> {
    ["303-1", "303-2", "808", "909"]
        .iter()
        .position(|&c| c == name)
        .map(|c| c as u8)
}

#[derive(Debug, Deserialize)]
struct Tb303 {
    length: Vec<(u8, f64)>,
    density: Quantiles,
    accent_rate: Quantiles,
    accent_mean: f64,
    slide_rate: Quantiles,
    slide_mean: f64,
    range: Quantiles,
    step_note: Vec<f64>,
    step_accent: Vec<f64>,
    step_slide: Vec<f64>,
    scales: Vec<(String, f64)>,
    roots: Vec<(u8, f64)>,
    intervals: Vec<(i32, f64)>,
    first_note: f64,
}

#[derive(Debug, Deserialize)]
struct Knobs303 {
    cutoff: Quantiles,
    resonance: Quantiles,
    env_mod: Quantiles,
    decay: Quantiles,
    accent: Quantiles,
    square: f64,
}

#[derive(Debug, Deserialize)]
struct Drum {
    length: Vec<(u8, f64)>,
    grid: HashMap<String, Vec<f64>>,
    #[serde(rename = "use")]
    use_share: HashMap<String, f64>,
    fingerprints: HashMap<String, f64>,
    loud: f64,
    flam: HashMap<String, f64>,
}

/// The styles in menu order; the first is "Any", built from every song.
pub fn styles() -> &'static [Style] {
    static STYLES: OnceLock<Vec<Style>> = OnceLock::new();
    STYLES.get_or_init(|| {
        let t: Table =
            serde_json::from_str(include_str!("gen_styles.json")).expect("gen_styles.json");
        t.styles
    })
}

/// The value at probability `u` of `q`, linear between its points.
fn quantile(q: &[(f64, f64)], u: f64) -> f64 {
    match q {
        [] => 0.0,
        [(_, v)] => *v,
        _ => {
            if u <= q[0].0 {
                return q[0].1;
            }
            for w in q.windows(2) {
                let ((p0, v0), (p1, v1)) = (w[0], w[1]);
                if u <= p1 {
                    let t = if p1 > p0 { (u - p0) / (p1 - p0) } else { 1.0 };
                    return v0 + (v1 - v0) * t;
                }
            }
            q[q.len() - 1].1
        }
    }
}

/// A value of `q` drawn between its quantiles `lo` and `hi`.
fn draw(q: &[(f64, f64)], rng: &mut Rng, lo: f64, hi: f64) -> f64 {
    quantile(q, lo + (hi - lo) * rng.unit())
}

/// One key of `d` drawn by its weight; `None` when `d` has no weight.
fn pick<T: Copy>(d: &[(T, f64)], rng: &mut Rng) -> Option<T> {
    let total: f64 = d.iter().map(|(_, w)| w.max(0.0)).sum();
    if total <= 0.0 {
        return None;
    }
    let mut x = rng.unit() * total;
    for (k, w) in d {
        x -= w.max(0.0);
        if x < 0.0 {
            return Some(*k);
        }
    }
    d.last().map(|(k, _)| *k)
}

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

/// Whether a pattern of the style gets the shuffle flag: the share of songs that use shuffle
/// times the share of their patterns that have it.
pub fn shuffle_flag(style: &Style, rng: &mut Rng) -> bool {
    rng.chance(style.shuffle_songs * style.shuffle_pattern_share)
}

/// Whether a pattern of a song that shuffles gets the shuffle flag: the share of such songs'
/// patterns that have it.
pub fn shuffle_flag_in_song(style: &Style, rng: &mut Rng) -> bool {
    rng.chance(style.shuffle_pattern_share)
}

/// A 303 line of the style for 303 `synth` (0 or 1): the 98 bytes of a pattern (module doc).
pub fn gen_303(style: &Style, synth: usize, shuffle: bool, rng: &mut Rng) -> Vec<u8> {
    let t = &style.tb303[synth.min(1)];
    let len = pick(&t.length, rng).unwrap_or(16).clamp(1, 16) as usize;
    let density = draw(&t.density, rng, 0.1, 0.9).clamp(0.06, 1.0);
    let note_mean = mean(&t.step_note[..16.min(t.step_note.len())]).max(0.01);
    let step = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(0.0);

    let mut notes = [false; 16];
    for (i, n) in notes.iter_mut().enumerate().take(len) {
        let p = if i == 0 {
            t.first_note
        } else {
            step(&t.step_note, i) * density / note_mean
        };
        *n = rng.chance(p.min(1.0));
    }
    if !notes.iter().any(|&n| n) {
        notes[0] = true;
    }

    let accent_scale = draw(&t.accent_rate, rng, 0.1, 0.9) / t.accent_mean.max(0.01);
    let slide_scale = draw(&t.slide_rate, rng, 0.1, 0.9) / t.slide_mean.max(0.01);

    let scale_name = t
        .scales
        .iter()
        .map(|(n, w)| (n.as_str(), *w))
        .collect::<Vec<_>>();
    let scale_name = pick(&scale_name, rng).unwrap_or("minor_pentatonic");
    let scale = SCALES
        .iter()
        .find(|(n, _)| *n == scale_name)
        .map_or(SCALES[0].1, |(_, s)| s);
    let root = pick(&t.roots, rng).unwrap_or(0) as i32 % 12;
    let range = draw(&t.range, rng, 0.1, 0.9).round().max(0.0) as i32;
    // the window: from a little below the key note to the rest of the range above it, inside
    // what the 303 can play (C an octave down to C two octaves up)
    let lo = (root - range * 2 / 5).max(-12);
    let hi = (lo + range).min(24);
    let in_key = |s: i32| scale.contains(&(s - root).rem_euclid(12));

    let mut semis = [root; 16];
    let mut cur = root;
    let mut first = true;
    for i in 0..len {
        if !notes[i] {
            continue;
        }
        if first {
            first = false;
        } else {
            let mut next = cur;
            for _ in 0..24 {
                let iv = pick(&t.intervals, rng).unwrap_or(0);
                let s = cur + iv;
                if (lo..=hi).contains(&s) && in_key(s) {
                    next = s;
                    break;
                }
            }
            cur = next;
        }
        semis[i] = cur;
    }

    let mut out = vec![shuffle as u8, len as u8];
    for i in 0..16 {
        let on = i < len && notes[i];
        let (note, up, down) = match semis[i] {
            s if s > 12 => (s - 12, true, false),
            s if s < 0 => (s + 12, false, true),
            s => (s, false, false),
        };
        let (mut accent, mut slide) = (false, false);
        if on {
            let n = step(&t.step_note, i).max(0.01);
            accent = rng.chance((step(&t.step_accent, i) / n * accent_scale).min(1.0));
            // a slide is heard only into a note: the next step's (the last slides into step 1)
            let into = notes[(i + 1) % len];
            slide = into && rng.chance((step(&t.step_slide, i) / n * slide_scale).min(1.0));
        }
        out.extend([
            note.clamp(0, 12) as u8,
            slide as u8,
            accent as u8,
            (on && up) as u8,
            (on && down) as u8,
            !on as u8,
        ]);
    }
    out
}

/// A drum pattern of the style for the TR-909 (`tr909`) or the TR-808: the 194 bytes (module
/// doc). Never empty.
pub fn gen_drums(style: &Style, tr909: bool, shuffle: bool, rng: &mut Rng) -> Vec<u8> {
    for _ in 0..8 {
        let b = drums_once(style, tr909, shuffle, rng);
        if b[2..].chunks(12).any(|s| s[1..].iter().any(|&v| v != 0)) {
            return b;
        }
    }
    // a style with almost no drums on this machine: a kick on the beat
    let mut b = vec![0u8; BYTES_DRUM];
    b[0] = shuffle as u8;
    b[1] = 16;
    for s in [0, 4, 8, 12] {
        b[2 + 12 * s + 1] = 1;
    }
    b
}

fn drums_once(style: &Style, tr909: bool, shuffle: bool, rng: &mut Rng) -> Vec<u8> {
    let (d, lanes) = if tr909 {
        (&style.tr909, &LANES_909)
    } else {
        (&style.tr808, &LANES_808)
    };
    let lane = |n: &str| lanes.iter().position(|&l| l == n).unwrap();
    let len = pick(&d.length, rng).unwrap_or(16).clamp(1, 16) as usize;
    let mut hit = [[false; 12]; 16];

    for (li, name) in lanes.iter().enumerate() {
        let used = d.use_share.get(*name).copied().unwrap_or(0.0);
        if used <= 0.0 || !rng.chance(used) {
            continue;
        }
        let Some(grid) = d.grid.get(*name) else {
            continue;
        };
        // the kick, snare, clap and hats may fill a bar; the colors (toms, rim, cymbals, cowbell)
        // are kept sparser, else every lane a song ever used plays at once
        let cap = if CORE.contains(name) { 0.95 } else { 0.5 };
        for (s, h) in hit.iter_mut().enumerate().take(len) {
            let p = grid.get(s).copied().unwrap_or(0.0) / used;
            h[li] = rng.chance(p.min(cap));
        }
    }

    let fp = |k: &str| d.fingerprints.get(k).copied().unwrap_or(0.0);
    let beats = |s: usize| s.is_multiple_of(4);
    let bd = lane("bd");
    // the kick: one of the three fingerprints, or the grid as drawn
    let kicks = [
        (0u8, fp("four_on_floor")),
        (1, fp("broken_kick")),
        (2, fp("no_kick")),
        (
            3,
            (1.0 - fp("four_on_floor") - fp("broken_kick") - fp("no_kick")).max(0.0),
        ),
    ];
    match pick(&kicks, rng).unwrap_or(3) {
        0 => (0..len).for_each(|s| hit[s][bd] = beats(s)),
        1 => {
            let grid = d.grid.get("bd").cloned().unwrap_or_default();
            let used = d.use_share.get("bd").copied().unwrap_or(1.0).max(0.01);
            for (s, h) in hit.iter_mut().enumerate().take(len) {
                h[bd] = s == 0
                    || if beats(s) {
                        rng.chance(0.2)
                    } else {
                        rng.chance((grid.get(s).copied().unwrap_or(0.0) / used).min(0.9))
                    };
            }
            // at least one kick off the beat, where the style puts them most
            if !(0..len).any(|s| hit[s][bd] && !beats(s)) && len > 6 {
                let offs: Vec<(usize, f64)> = (1..len)
                    .filter(|&s| !beats(s))
                    .map(|s| (s, grid.get(s).copied().unwrap_or(0.0) + 0.01))
                    .collect();
                if let Some(s) = pick(&offs, rng) {
                    hit[s][bd] = true;
                }
            }
        }
        2 => (0..len).for_each(|s| hit[s][bd] = false),
        _ => {}
    }
    if rng.chance(fp("backbeat_2_4")) {
        let (sd, cp) = (lane("sd"), lane("cp"));
        let w = |n: &str| d.use_share.get(n).copied().unwrap_or(0.0) + 0.01;
        let l = pick(&[(sd, w("sd")), (cp, w("cp"))], rng).unwrap_or(sd);
        for s in [4, 12] {
            if s < len {
                hit[s][l] = true;
            }
        }
    }
    let (ch, oh) = (lane("ch"), lane("oh"));
    if rng.chance(fp("offbeat_open_hat")) {
        for s in [2, 6, 10, 14] {
            if s < len {
                hit[s][oh] = true;
            }
        }
    }
    if rng.chance(fp("sixteenth_hats")) {
        (0..len).for_each(|s| hit[s][ch] = true);
    }
    if tr909 {
        // the 909's hi-hats share a voice: the open hat wins its step
        (0..len).for_each(|s| hit[s][ch] &= !hit[s][oh]);
    }

    // the accent only where something plays, on at most a few of those steps
    for h in hit.iter_mut().take(len) {
        h[0] &= h[1..].iter().any(|&x| x);
    }
    let ac_cap = 0.6;
    for h in hit.iter_mut().take(len) {
        h[0] = h[0] && rng.chance(ac_cap);
    }

    // a 909 lane is loud or soft as a whole, with a hit in ten the other way
    let loud: [bool; 12] = std::array::from_fn(|_| rng.chance(d.loud));
    let mut b = vec![0u8; BYTES_DRUM];
    b[0] = shuffle as u8;
    b[1] = len as u8;
    for (s, h) in hit.iter().enumerate().take(len) {
        for (li, name) in lanes.iter().enumerate() {
            if !h[li] {
                continue;
            }
            let v = if !tr909 {
                1
            } else if li == 0 {
                2
            } else if rng.chance(d.flam.get(*name).copied().unwrap_or(0.0)) {
                3
            } else if loud[li] != rng.chance(0.1) {
                2
            } else {
                1
            };
            b[2 + 12 * s + li] = v;
        }
    }
    b
}

/// The song settings of a style: tempo, shuffle and the 303s' sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The tempo in BPM.
    pub tempo: u32,
    /// The shuffle amount 0..=127 when the song shuffles.
    pub shuffle: Option<u8>,
    /// Per 303: (control name, value 0..=127) for cutoff, resonance, env mod, decay, accent.
    pub knobs: [[(&'static str, u8); 5]; 2],
    /// Per 303: the square wave (else saw).
    pub square: [bool; 2],
    /// The drum machines' knobs, the mixer and the effects: (control id, value 0..=127, or
    /// the number for a display such as `delay.steps`, or 0/1 for a switch).
    pub controls: Vec<(String, i32)>,
}

/// Settings drawn from the style's ranges. The 303s' tuning is left alone (a drawn tuning
/// puts the two 303s in different keys).
pub fn gen_settings(style: &Style, rng: &mut Rng) -> Settings {
    let tempo = draw(&style.tempo, rng, 0.1, 0.9).round().clamp(20.0, 500.0) as u32;
    let shuffle = rng.chance(style.shuffle_songs).then(|| {
        draw(&style.shuffle_amount, rng, 0.1, 0.9)
            .round()
            .clamp(0.0, 127.0) as u8
    });
    let mut knobs = [[("cutoff", 0u8); 5]; 2];
    let mut square = [false; 2];
    for k in 0..2 {
        let s = &style.knobs303[k];
        let mut v = |q: &Quantiles| draw(q, rng, 0.25, 0.9).round().clamp(0.0, 127.0) as u8;
        let (mut cutoff, reso, envmod, decay, accent) = (
            v(&s.cutoff),
            v(&s.resonance),
            v(&s.env_mod),
            v(&s.decay),
            v(&s.accent),
        );
        // a closed filter with no envelope is all but silent
        if (cutoff as u32 + envmod as u32) < 40 {
            cutoff = 40;
        }
        knobs[k] = [
            ("cutoff", cutoff),
            ("reso", reso),
            ("envmod", envmod),
            ("decay", decay),
            ("accent", accent),
        ];
        square[k] = rng.chance(s.square);
    }
    let controls = gen_controls(style, rng);
    Settings {
        tempo,
        shuffle,
        knobs,
        square,
        controls,
    }
}

/// The drum machines' knobs, the mixer and the effects of a style (in sorted order, so a seed
/// gives the same settings).
fn gen_controls(style: &Style, rng: &mut Rng) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    let val = |q: &Quantiles, rng: &mut Rng, lo: f64, hi: f64| {
        draw(q, rng, lo, hi).round().clamp(0.0, 127.0) as i32
    };
    for table in [&style.knobs808, &style.knobs909] {
        let mut ids: Vec<&String> = table.keys().collect();
        ids.sort();
        for id in ids {
            let mut v = val(&table[id], rng, 0.25, 0.9);
            // a level knob turned down silences its drum: keep it audible
            if id.ends_with("_level") {
                v = v.max(48);
            }
            out.push((id.clone(), v));
        }
    }
    let fx = &style.fx;
    // the mixer: every channel's level and delay send, its distortion send on or off
    for c in 0..4 {
        let level = val(&fx.level[c], rng, 0.3, 0.95).max(70);
        out.push((format!("mixer{}.level", c + 1), level));
        out.push((
            format!("mixer{}.delay", c + 1),
            val(&fx.delay_send[c], rng, 0.1, 0.9),
        ));
        out.push((
            format!("mixer{}.dist", c + 1),
            rng.chance(fx.dist_send[c]) as i32,
        ));
    }
    // the delay and the distortion
    out.push(("delay.on".into(), rng.chance(fx.delay_on) as i32));
    out.push((
        "delay.steps".into(),
        pick(&fx.delay_steps, rng).unwrap_or(3).clamp(1, 32),
    ));
    out.push(("delay.triplet".into(), rng.chance(fx.delay_triplet) as i32));
    out.push((
        "delay.feedback".into(),
        val(&fx.delay_feedback, rng, 0.1, 0.9).min(100),
    ));
    out.push(("dist.on".into(), rng.chance(fx.dist_on) as i32));
    out.push(("dist.amount".into(), val(&fx.dist_amount, rng, 0.1, 0.9)));
    // the PCF: on a row or off; the compressor: on the master, on a row or off
    let pcf: Vec<(&str, f64)> = fx.pcf.iter().map(|(k, w)| (k.as_str(), *w)).collect();
    match pick(&pcf, rng).and_then(channel_of) {
        Some(c) => {
            out.push(("mixer.pcf_id".into(), c as i32 + 1));
            out.push(("pcf.on".into(), 1));
            out.push((
                "pcf.pattern".into(),
                pick(&fx.pcf_pattern, rng).unwrap_or(0).clamp(0, 54),
            ));
        }
        None => out.push(("mixer.pcf_id".into(), 0)),
    }
    let comp: Vec<(&str, f64)> = fx.comp.iter().map(|(k, w)| (k.as_str(), *w)).collect();
    match pick(&comp, rng) {
        Some("master") => {
            out.push(("mixer.comp_id".into(), 1));
            out.push(("comp.on".into(), 1));
        }
        Some(k) if channel_of(k).is_some() => {
            out.push(("mixer.comp_id".into(), channel_of(k).unwrap() as i32 + 2));
            out.push(("comp.on".into(), 1));
        }
        _ => out.push(("mixer.comp_id".into(), 0)),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(id: &str) -> &'static Style {
        styles().iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn the_table_loads_with_every_style() {
        let s = styles();
        assert!(s.len() >= 10);
        assert_eq!(s[0].id, "_all");
        for st in s {
            assert_eq!(st.tb303[0].step_note.len(), 16, "{}", st.id);
            assert!(st.tr909.grid.contains_key("bd"), "{}", st.id);
        }
    }

    #[test]
    fn quantiles_interpolate() {
        let q = vec![(0.0, 0.0), (0.5, 10.0), (1.0, 30.0)];
        assert_eq!(quantile(&q, 0.25), 5.0);
        assert_eq!(quantile(&q, 0.75), 20.0);
        assert_eq!(quantile(&q, 2.0), 30.0);
    }

    #[test]
    fn a_303_line_is_a_valid_pattern_in_the_303s_range() {
        let mut rng = Rng::new(7);
        for st in styles() {
            for k in 0..2 {
                for _ in 0..50 {
                    let p = gen_303(st, k, false, &mut rng);
                    assert_eq!(p.len(), BYTES_303);
                    assert!((1..=16).contains(&p[1]));
                    let mut notes = 0;
                    for s in p[2..].chunks(6) {
                        assert!(s[0] <= 12);
                        assert!(s[1..].iter().all(|&b| b <= 1));
                        assert!(!(s[3] == 1 && s[4] == 1), "never up and down");
                        if s[5] == 0 {
                            notes += 1;
                        } else {
                            assert_eq!(&s[1..5], &[0, 0, 0, 0], "a rest has no flags");
                        }
                    }
                    assert!(notes > 0, "{}", st.id);
                }
            }
        }
    }

    #[test]
    fn drum_patterns_are_valid_and_never_empty() {
        let mut rng = Rng::new(11);
        for st in styles() {
            for tr909 in [false, true] {
                for _ in 0..50 {
                    let p = gen_drums(st, tr909, true, &mut rng);
                    assert_eq!(p.len(), BYTES_DRUM);
                    assert_eq!(p[0], 1);
                    let max = if tr909 { 3 } else { 1 };
                    assert!(p[2..].iter().all(|&v| v <= max));
                    assert!(p[2..].chunks(12).any(|s| s[1..].iter().any(|&v| v != 0)));
                    if tr909 {
                        for s in p[2..].chunks(12) {
                            assert!(s[8] == 0 || s[9] == 0, "909 hats never together");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn house_on_the_909_is_mostly_four_on_the_floor() {
        let mut rng = Rng::new(3);
        let st = style("house");
        let n = 400;
        let four = (0..n)
            .filter(|_| {
                let p = gen_drums(st, true, false, &mut rng);
                let len = p[1] as usize;
                (0..len).step_by(4).all(|s| p[2 + 12 * s + 1] != 0)
            })
            .count();
        assert!(four * 100 / n >= 70, "{four} of {n}");
    }

    #[test]
    fn the_same_seed_gives_the_same_patterns() {
        let st = style("trance");
        let a = gen_303(st, 0, false, &mut Rng::new(42));
        let b = gen_303(st, 0, false, &mut Rng::new(42));
        assert_eq!(a, b);
        let a = gen_drums(st, true, false, &mut Rng::new(42));
        let b = gen_drums(st, true, false, &mut Rng::new(42));
        assert_eq!(a, b);
    }

    #[test]
    fn settings_stay_in_range_and_follow_the_style_tempo() {
        let mut rng = Rng::new(5);
        let dnb: Vec<u32> = (0..200)
            .map(|_| gen_settings(style("drum_and_bass"), &mut rng).tempo)
            .collect();
        let slow: Vec<u32> = (0..200)
            .map(|_| gen_settings(style("feat_slow_under_110"), &mut rng).tempo)
            .collect();
        let avg = |v: &[u32]| v.iter().sum::<u32>() / v.len() as u32;
        assert!(
            avg(&dnb) > avg(&slow) + 30,
            "{} vs {}",
            avg(&dnb),
            avg(&slow)
        );
        for st in styles() {
            let s = gen_settings(st, &mut rng);
            assert!(
                s.controls.iter().any(|(id, _)| id == "tr909.bd_level"),
                "{}",
                st.id
            );
            assert!(
                s.controls.iter().any(|(id, _)| id == "mixer4.level"),
                "{}",
                st.id
            );
            for (id, v) in &s.controls {
                assert!((0..=127).contains(v), "{id} {v}");
                if id.ends_with("_level") || id.ends_with(".level") {
                    assert!(*v >= 48, "{id} audible: {v}");
                }
            }
            assert!((20..=500).contains(&s.tempo));
            for k in s.knobs {
                assert!(k.iter().all(|(_, v)| *v <= 127));
            }
        }
    }
}

#[cfg(test)]
mod show {
    use super::*;
    #[test]
    #[ignore]
    fn show() {
        let mut rng = Rng::new(1234);
        for id in ["house", "trance", "drum_and_bass", "acid"] {
            let st = styles().iter().find(|s| s.id == id).unwrap();
            println!("== {id}");
            let d = gen_drums(st, true, false, &mut rng);
            for (li, n) in LANES_909.iter().enumerate() {
                let row: String = (0..16)
                    .map(|s| match d[2 + 12 * s + li] {
                        0 => '.',
                        1 => 'x',
                        2 => 'X',
                        _ => 'f',
                    })
                    .collect();
                println!("909 {n:>2} {row}");
            }
            let p = gen_303(st, 0, false, &mut rng);
            let names = [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B", "C'",
            ];
            let line: Vec<String> = p[2..]
                .chunks(6)
                .map(|s| {
                    if s[5] == 1 {
                        "--".into()
                    } else {
                        format!(
                            "{}{}{}{}",
                            names[s[0] as usize],
                            if s[3] == 1 {
                                "^"
                            } else if s[4] == 1 {
                                "v"
                            } else {
                                ""
                            },
                            if s[2] == 1 { "A" } else { "" },
                            if s[1] == 1 { "~" } else { "" }
                        )
                    }
                })
                .collect();
            println!("303 len {} : {}", p[1], line.join(" "));
        }
    }
}
