//! Edit > Randomize 303 Pattern (this fork's addition, after the 303 randomizer of upstream pull
//! request 9 by lovkov-ops): a new random line for a 303 pattern, in a scale on the key of the
//! line it replaces.
//!
//! The key is the pitch class the pattern's notes use most (the earliest of a tie); a pattern
//! with no note gets a random key. The scale is one of [`SCALES`] that holds every pitch class
//! the pattern plays, picked at random (any of them when none holds them all). Then each of the
//! 16 steps is a note with a chance drawn per line (55% to 90%); the first step is always the
//! key note. A note is the key note about one time in three, else any note of the scale in the
//! 303's octave (tones 0 to 12). Accent is on about one note in four, slide about one in five
//! (only before another note, where it is heard), and UP or DOWN (never both) about one in
//! eight each. A rest keeps a note of the scale and no flag. The shuffle flag and the length
//! stay.
//!
//! The random numbers are the pull request's xorshift64* ([`Rng`]), so a seed gives the same
//! line every time.

/// A small random number generator (xorshift64*), as pull request 9's: enough for musical
/// randomness, no crate.
#[derive(Clone, Copy, Debug)]
pub struct Rng(u64);

impl Rng {
    /// A generator from `seed` (any value; 0 is replaced).
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        })
    }

    /// A generator seeded from the clock (natively) or the browser's `Math.random` (the web).
    pub fn from_entropy() -> Self {
        #[cfg(target_arch = "wasm32")]
        let seed = (js_sys::Math::random() * u64::MAX as f64) as u64;
        #[cfg(not(target_arch = "wasm32"))]
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64);
        Self::new(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// A number in 0.0..1.0.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// True with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    /// A number in 0..n (n > 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize % n
    }
}

/// The scales a line is drawn from: the name and the notes as semitones above the key note
/// (from pull request 9's list, the ones that suit a bass line).
pub const SCALES: [(&str, &[u8]); 9] = [
    ("MINOR", &[0, 2, 3, 5, 7, 8, 10]),
    ("DORIAN", &[0, 2, 3, 5, 7, 9, 10]),
    ("PHRYGIAN", &[0, 1, 3, 5, 7, 8, 10]),
    ("HARM MINOR", &[0, 2, 3, 5, 7, 8, 11]),
    ("MIN PENTA", &[0, 3, 5, 7, 10]),
    ("MIN BLUES", &[0, 3, 5, 6, 7, 10]),
    ("MAJOR", &[0, 2, 4, 5, 7, 9, 11]),
    ("MIXOLYDIAN", &[0, 2, 4, 5, 7, 9, 10]),
    ("MAJ PENTA", &[0, 2, 4, 7, 9]),
];

/// The bytes of a 303 pattern: the shuffle flag, the length, 16 steps of 6 bytes (note, slide,
/// accent, up, down, rest).
pub const PATTERN_LEN: usize = 98;

/// The share of steps that are notes is drawn per line from this range.
pub const NOTE_DENSITY: (f64, f64) = (0.55, 0.90);
/// The chance a note is the key note.
pub const KEY_NOTE_CHANCE: f64 = 0.35;
/// The chances of the flags on a note.
pub const ACCENT_CHANCE: f64 = 0.25;
pub const SLIDE_CHANCE: f64 = 0.20;
pub const OCTAVE_CHANCE: f64 = 0.125;

/// The notes of scale `scale` on key `key` (0 to 11), as a pitch-class mask: bit n for pitch
/// class n.
pub fn mask(scale: usize, key: u8) -> u16 {
    SCALES[scale]
        .1
        .iter()
        .fold(0, |m, &s| m | 1 << ((s + key) % 12))
}

/// The pitch classes the notes of `pattern` (98 bytes) play, as a mask, and the key: the pitch
/// class played most, the earliest of a tie; `None` with no note.
pub fn key_of(pattern: &[u8]) -> (u16, Option<u8>) {
    let mut count = [0u32; 12];
    let mut first = [usize::MAX; 12];
    for (i, s) in pattern[2..PATTERN_LEN].chunks(6).enumerate() {
        if s[5] == 0 {
            let pc = (s[0] % 12) as usize;
            count[pc] += 1;
            first[pc] = first[pc].min(i);
        }
    }
    let used = (0..12)
        .filter(|&pc| count[pc] > 0)
        .fold(0u16, |m, pc| m | 1 << pc);
    let key = (0..12u8)
        .filter(|&pc| count[pc as usize] > 0)
        .max_by_key(|&pc| (count[pc as usize], std::cmp::Reverse(first[pc as usize])));
    (used, key)
}

/// `pattern` (a 303 pattern, 98 bytes) with 16 new random steps (module doc); the shuffle flag
/// and the length stay.
pub fn randomize(pattern: &[u8], rng: &mut Rng) -> Vec<u8> {
    assert_eq!(pattern.len(), PATTERN_LEN, "a 303 pattern");
    let (used, key) = key_of(pattern);
    let key = key.unwrap_or_else(|| rng.below(12) as u8);
    let fits: Vec<usize> = (0..SCALES.len())
        .filter(|&s| used & !mask(s, key) == 0)
        .collect();
    let scale = if fits.is_empty() {
        rng.below(SCALES.len())
    } else {
        fits[rng.below(fits.len())]
    };
    let m = mask(scale, key);
    let tones: Vec<u8> = (0..=12u8).filter(|&n| m & (1 << (n % 12)) != 0).collect();
    let roots: Vec<u8> = (0..=12u8).filter(|&n| n % 12 == key).collect();
    let density = NOTE_DENSITY.0 + (NOTE_DENSITY.1 - NOTE_DENSITY.0) * rng.unit();

    let notes: [bool; 16] = std::array::from_fn(|i| i == 0 || rng.chance(density));
    let mut out = pattern[..2].to_vec();
    for i in 0..16 {
        let note = if notes[i] && (i == 0 || rng.chance(KEY_NOTE_CHANCE)) {
            roots[rng.below(roots.len())]
        } else {
            tones[rng.below(tones.len())]
        };
        let (mut slide, mut accent, mut up, mut down) = (false, false, false, false);
        if notes[i] {
            accent = rng.chance(ACCENT_CHANCE);
            // a slide is heard only into a note: the next step's (step 16 slides into step 1)
            slide = notes[(i + 1) % 16] && rng.chance(SLIDE_CHANCE);
            let r = rng.unit();
            up = r < OCTAVE_CHANCE;
            down = !up && r < 2.0 * OCTAVE_CHANCE;
        }
        out.extend([
            note,
            slide as u8,
            accent as u8,
            up as u8,
            down as u8,
            !notes[i] as u8,
        ]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pattern with shuffle on, length 12, and the given notes (None: a rest).
    fn pattern(notes: &[Option<u8>]) -> Vec<u8> {
        let mut p = vec![1, 12];
        for i in 0..16 {
            match notes.get(i).copied().flatten() {
                Some(n) => p.extend([n, 0, 0, 0, 0, 0]),
                None => p.extend([0, 0, 0, 0, 0, 1]),
            }
        }
        p
    }

    fn steps(p: &[u8]) -> impl Iterator<Item = &[u8]> {
        p[2..].chunks(6)
    }

    #[test]
    fn the_bytes_are_a_valid_303_pattern_and_keep_shuffle_and_length() {
        let mut rng = Rng::new(5);
        for _ in 0..200 {
            let p = randomize(&pattern(&[Some(3), None, Some(10)]), &mut rng);
            assert_eq!(p.len(), PATTERN_LEN);
            assert_eq!(&p[..2], &[1, 12]);
            for s in steps(&p) {
                assert!(s[0] <= 12, "tone {}", s[0]);
                assert!(s[1..].iter().all(|&b| b <= 1), "{s:?}");
                assert!(!(s[3] == 1 && s[4] == 1), "up and down");
                if s[5] == 1 {
                    assert_eq!(&s[1..5], &[0, 0, 0, 0], "a rest has no flag");
                }
            }
        }
    }

    #[test]
    fn a_seed_gives_the_same_line() {
        let p = pattern(&[Some(7), Some(7), Some(10)]);
        let a = randomize(&p, &mut Rng::new(42));
        let b = randomize(&p, &mut Rng::new(42));
        let c = randomize(&p, &mut Rng::new(43));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn the_line_keeps_the_key_and_a_scale_that_holds_the_old_notes() {
        // G minor-ish: G (7) most, then A# (10) and D (2)
        let old = pattern(&[Some(7), Some(10), Some(7), Some(2), Some(7)]);
        let (used, key) = key_of(&old);
        assert_eq!(key, Some(7));
        let mut rng = Rng::new(9);
        for _ in 0..200 {
            let p = randomize(&old, &mut rng);
            let first = &p[2..8];
            assert_eq!((first[0] % 12, first[5]), (7, 0), "step 1 is the key note");
            let tones = steps(&p).fold(0u16, |m, s| m | 1 << (s[0] % 12));
            // some scale on G holds both the old notes and every new one
            assert!(
                (0..SCALES.len()).any(|s| used & !mask(s, 7) == 0 && tones & !mask(s, 7) == 0),
                "{tones:012b}"
            );
        }
    }

    #[test]
    fn the_densities_are_musical() {
        let mut rng = Rng::new(77);
        let (mut notes, mut accents, mut slides, mut octaves, mut keys) = (0, 0, 0, 0, 0);
        let n = 1000;
        for _ in 0..n {
            let p = randomize(&pattern(&[Some(0)]), &mut rng);
            for s in steps(&p).filter(|s| s[5] == 0) {
                notes += 1;
                accents += s[2] as usize;
                slides += s[1] as usize;
                octaves += (s[3] | s[4]) as usize;
                keys += (s[0] % 12 == 0) as usize;
            }
        }
        let share = |x: usize, of: usize| x as f64 / of as f64;
        let note_share = share(notes, 16 * n);
        assert!((0.65..0.85).contains(&note_share), "notes {note_share}");
        assert!((0.20..0.30).contains(&share(accents, notes)), "accents");
        // slides only before a note, so a little under 20% of the notes
        assert!((0.10..0.20).contains(&share(slides, notes)), "slides");
        assert!((0.20..0.30).contains(&share(octaves, notes)), "up or down");
        assert!(share(keys, notes) > 0.35, "the key note leads");
    }

    #[test]
    fn an_empty_pattern_gets_a_key_and_a_line() {
        let empty = pattern(&[]);
        assert_eq!(key_of(&empty), (0, None));
        let p = randomize(&empty, &mut Rng::new(1));
        assert_ne!(p, empty);
        assert_eq!(p[2 + 5], 0, "step 1 is a note");
    }

    #[test]
    fn the_key_is_the_note_played_most_the_earliest_of_a_tie() {
        assert_eq!(key_of(&pattern(&[Some(5), Some(9), Some(9)])).1, Some(9));
        assert_eq!(key_of(&pattern(&[Some(5), Some(9)])).1, Some(5));
        // the C an octave up (tone 12) is C
        assert_eq!(key_of(&pattern(&[Some(12), Some(0), Some(4)])).1, Some(0));
    }
}
