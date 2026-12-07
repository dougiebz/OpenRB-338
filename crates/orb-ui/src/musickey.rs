//! Musical keys of 303 patterns and songs (this fork's addition; plan
//! `docs/PLAN_key_tempo_dj_songs_v1.0_2026-12-03.md` in the fork's project folder).
//!
//! A pattern's key comes from a count of its pitch classes (the steps inside its length that
//! are notes; an accented note counts 1.5) matched against the Krumhansl-Kessler key profiles,
//! 12 major and 12 minor keys, by correlation. A line of one pitch class is that note's minor
//! key (acid's habit). The key a 303 plays is the pattern's key moved by its Tune knob
//! ([`tune_semis`]).

use serde::{Deserialize, Serialize};

pub const NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// Krumhansl and Kessler's probe-tone ratings (1982), from the tonic up.
const MAJOR: [f32; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR: [f32; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

/// The 303's tune table in semitones, indexed by `tune >> 2` (the engine's `TUNE_TABLE`, its
/// first 32 entries; `crates/orb-engine/src/tb303.rs`).
const TUNE: [i8; 32] = [
    -12, -12, -11, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7,
    8, 9, 10, 11, 12, 12,
];

/// The semitones the 303's Tune knob (engine value 0..127) moves its notes.
pub fn tune_semis(tune: u8) -> i32 {
    i32::from(TUNE[usize::from(tune.min(127) >> 2)])
}

/// A key: its tonic (0 C .. 11 B) and major or minor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Key {
    pub tonic: u8,
    pub minor: bool,
}

impl Key {
    /// The key as one byte: `tonic * 2 + minor` (0..24).
    pub fn code(self) -> u8 {
        self.tonic * 2 + self.minor as u8
    }

    pub fn from_code(c: u8) -> Option<Key> {
        (c < 24).then_some(Key {
            tonic: c / 2,
            minor: c % 2 == 1,
        })
    }

    /// The key `semis` semitones up (down when negative).
    pub fn moved(self, semis: i32) -> Key {
        Key {
            tonic: (i32::from(self.tonic) + semis).rem_euclid(12) as u8,
            minor: self.minor,
        }
    }

    /// "A minor", "C major".
    pub fn name(self) -> String {
        format!(
            "{} {}",
            NAMES[usize::from(self.tonic % 12)],
            if self.minor { "minor" } else { "major" }
        )
    }

    /// "Am", "C".
    pub fn short(self) -> String {
        format!(
            "{}{}",
            NAMES[usize::from(self.tonic % 12)],
            if self.minor { "m" } else { "" }
        )
    }
}

/// The pitch-class count of the 303 pattern `b` (98 bytes): the notes inside its length; an
/// accented note counts 1.5.
pub fn histogram(b: &[u8]) -> [f32; 12] {
    let mut h = [0.0; 12];
    if b.len() < 98 {
        return h;
    }
    let len = usize::from(b[1]).clamp(1, 16);
    for s in 0..len {
        let st = &b[2 + 6 * s..2 + 6 * s + 6];
        if st[5] != 0 {
            continue;
        }
        let semi = i32::from(st[0]) + 12 * i32::from(st[3]) - 12 * i32::from(st[4]);
        let w = if st[2] != 0 { 1.5 } else { 1.0 };
        h[semi.rem_euclid(12) as usize] += w;
    }
    h
}

/// `h` moved `semis` semitones up.
pub fn rotated(h: &[f32; 12], semis: i32) -> [f32; 12] {
    std::array::from_fn(|i| h[(i as i32 - semis).rem_euclid(12) as usize])
}

fn correlation(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let ma = a.iter().sum::<f32>() / 12.0;
    let mb = b.iter().sum::<f32>() / 12.0;
    let (mut n, mut da, mut db) = (0.0, 0.0, 0.0);
    for i in 0..12 {
        let (x, y) = (a[i] - ma, b[i] - mb);
        n += x * y;
        da += x * x;
        db += y * y;
    }
    if da <= 0.0 || db <= 0.0 {
        0.0
    } else {
        n / (da * db).sqrt()
    }
}

/// The key of the pitch-class count `h`; `None` without notes.
pub fn detect(h: &[f32; 12]) -> Option<Key> {
    let total: f32 = h.iter().sum();
    if total <= 0.0 {
        return None;
    }
    let used = h.iter().filter(|&&x| x > 0.0).count();
    let top = (0..12)
        .max_by(|&a, &b| h[a].total_cmp(&h[b]).then(b.cmp(&a)))
        .unwrap_or(0) as u8;
    if used == 1 {
        return Some(Key {
            tonic: top,
            minor: true,
        });
    }
    let mut best: Option<(f32, Key)> = None;
    for tonic in 0..12u8 {
        for minor in [true, false] {
            let profile = if minor { &MINOR } else { &MAJOR };
            let p = rotated(profile, i32::from(tonic));
            let mut score = correlation(h, &p);
            // ties and near-ties: the most played note as the tonic, then minor
            if tonic == top {
                score += 0.02;
            }
            if minor {
                score += 0.005;
            }
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, Key { tonic, minor }));
            }
        }
    }
    best.map(|(_, k)| k)
}

/// The semitones (-5..=6) that move a line in key `from` into key `to` (this fork's library
/// picks): the shortest move between their tonics, a major key taken as its relative minor (C
/// major as A minor), so a line keeps its own mode and lands on the other key's notes.
pub fn shift_to(from: Key, to: Key) -> i32 {
    let minor_tonic = |k: Key| {
        if k.minor {
            i32::from(k.tonic)
        } else {
            i32::from(k.tonic) + 9
        }
    };
    let d = (minor_tonic(to) - minor_tonic(from)).rem_euclid(12);
    if d > 6 { d - 12 } else { d }
}

/// The written key of the 303 pattern `b` (as at the Tune knob's center).
pub fn pattern_key(b: &[u8]) -> Option<Key> {
    detect(&histogram(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_to_takes_the_shortest_move_and_relative_keys() {
        let k = |tonic, minor| Key { tonic, minor };
        assert_eq!(shift_to(k(0, true), k(11, true)), -1, "Cm to Bm");
        assert_eq!(shift_to(k(0, true), k(7, true)), -5, "Cm to Gm");
        assert_eq!(shift_to(k(0, true), k(6, true)), 6, "Cm to F#m");
        assert_eq!(
            shift_to(k(0, false), k(9, true)),
            0,
            "C major is A minor's notes"
        );
        assert_eq!(
            shift_to(k(0, false), k(11, true)),
            2,
            "C major to B minor's notes"
        );
    }

    /// A 303 pattern of `notes` (semitones from C, `None` a rest), 16 steps.
    fn pat(notes: &[Option<i32>]) -> Vec<u8> {
        let mut b = vec![0u8; 98];
        b[1] = notes.len() as u8;
        for s in 0..16 {
            let i = 2 + 6 * s;
            match notes.get(s).copied().flatten() {
                Some(n) => {
                    let (note, up, down) = if n > 12 {
                        (n - 12, 1, 0)
                    } else if n < 0 {
                        (n + 12, 0, 1)
                    } else {
                        (n, 0, 0)
                    };
                    b[i] = note as u8;
                    b[i + 3] = up;
                    b[i + 4] = down;
                }
                None => b[i + 5] = 1,
            }
        }
        b
    }

    #[test]
    fn a_minor_line_is_a_minor() {
        // A C E G A C E A: the A minor triad and its seventh
        let b = pat(&[
            Some(9),
            Some(12),
            Some(16),
            Some(19),
            Some(9),
            Some(12),
            Some(16),
            Some(9),
        ]);
        assert_eq!(pattern_key(&b).unwrap().short(), "Am");
    }

    #[test]
    fn a_c_major_scale_is_c_major() {
        let b = pat(&[
            Some(0),
            Some(2),
            Some(4),
            Some(5),
            Some(7),
            Some(9),
            Some(11),
            Some(12),
            Some(0),
            Some(4),
            Some(7),
            Some(0),
        ]);
        assert_eq!(pattern_key(&b).unwrap().name(), "C major");
    }

    #[test]
    fn one_note_is_that_notes_minor_and_rests_are_none() {
        assert_eq!(
            pattern_key(&pat(&[Some(5), None, Some(17), None])),
            Some(Key {
                tonic: 5,
                minor: true
            })
        );
        assert_eq!(pattern_key(&pat(&[None, None])), None);
    }

    #[test]
    fn tune_moves_the_key_and_codes_round_trip() {
        assert_eq!(tune_semis(64), 0);
        assert_eq!(tune_semis(0), -12);
        assert_eq!(tune_semis(127), 12);
        assert_eq!(tune_semis(76), 1);
        assert_eq!(tune_semis(80), 2);
        let k = Key {
            tonic: 9,
            minor: true,
        };
        assert_eq!(k.moved(3).short(), "Cm");
        assert_eq!(k.moved(-10).short(), "Bm");
        for c in 0..24 {
            assert_eq!(Key::from_code(c).unwrap().code(), c);
        }
        assert_eq!(Key::from_code(24), None);
    }

    #[test]
    fn steps_past_the_length_do_not_count() {
        let mut b = pat(&[Some(0), Some(0), Some(0), Some(0)]);
        // a note after the length
        b[2 + 6 * 5] = 6;
        b[2 + 6 * 5 + 5] = 0;
        assert_eq!(histogram(&b)[6], 0.0);
    }
}
