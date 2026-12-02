//! This fork's per-section MIDI activity LEDs (not upstream's): one small green LED on each
//! section's pattern strip (303-1, 303-2, 808, 909), lit for [`FLASH`] seconds after MIDI
//! arrives on that section's channel (channels 1..4, `docs/midi.md` section 5.1), as counted by
//! the player ([`orb_player::Snapshot::section_midi_in`]). Options > Show MIDI LEDs per Section
//! hides them ([`crate::settings::Settings::section_midi_leds`], on by default).
//!
//! The LEDs are an overlay drawn after the skin, whatever skin is active: no skin's art has
//! them. Each sits right of the "BANK:" label of its pattern strip, between the pattern buttons
//! and the bank buttons, a place both the modern and the classic panel leave free
//! ([`rect`]). Only the plugin feeds the counts; the standalone app has no MIDI input yet
//! (task-188), so its LEDs stay dark.

use egui::Ui;

use crate::app::View;
use crate::settings::Theme;

/// How long a section's LED stays lit after a message, in seconds: the transport's MIDI LED's.
pub const FLASH: f64 = crate::embed::MIDI_FLASH;

/// Section 303-1's LED in panel pixels (x, y, w, h) on the modern skin: right of "BANK:",
/// between the pattern buttons' bottom (103.8) and the bank buttons' top (115.6). The other
/// sections are [`ROW`] lower each.
///
/// 7 x 7 is the art's own size, as the compressor's gain-reduction LEDs draw it. Drawn larger
/// (it was 9 x 9) the part is denser than `PREVIEW_DENSITY` allows at the panel's own size, so
/// the first frames rasterize a preview and a background thread asks for a repaint when the
/// full size is done, at a time no frame can predict: a still panel then asked for a repaint.
pub const MODERN: (f32, f32, f32, f32) = (73.5, 106.7, 7.0, 7.0);
/// The same on the classic skin (`assets/ui/classic.tsv`): its pattern strip draws "BANK:" and
/// the buttons where the modern one does, so the place is the same.
pub const CLASSIC: (f32, f32, f32, f32) = MODERN;
/// The height of a section's row (the `row` areas of both tables: y 50, 165, 280, 395).
pub const ROW: f32 = 115.0;

/// The art parts: dark and lit (green, as the transport's MIDI LED).
pub const PART_OFF: &str = "gr_led_off_g";
pub const PART_ON: &str = "gr_led_green";

/// Section `section`'s (0..=3) LED on `theme`'s panel, in panel pixels.
pub fn rect(theme: Theme, section: usize) -> (f32, f32, f32, f32) {
    let (x, y, w, h) = match theme {
        Theme::Classic => CLASSIC,
        _ => MODERN,
    };
    (x, y + ROW * section as f32, w, h)
}

/// The LEDs' state between frames.
#[derive(Clone, Debug, Default)]
pub struct SectionLeds {
    /// The counts last seen.
    seen: Option<[u64; 4]>,
    /// The egui time until which each LED is lit.
    until: [f64; 4],
    /// What the last frame drew: `None` when the LEDs are hidden.
    shown: Option<[bool; 4]>,
    /// The counts taken since the last frame drew ([`SectionLeds::take_counts`]).
    counts: Option<[u64; 4]>,
}

impl SectionLeds {
    /// Takes the counts of this frame (`None`: no player) at egui time `now` and gives which
    /// LEDs are lit: a count that changed since the last frame lights its LED for [`FLASH`].
    /// The first counts seen light nothing.
    pub fn update(&mut self, counts: Option<[u64; 4]>, now: f64) -> [bool; 4] {
        if let Some(c) = counts {
            if let Some(seen) = self.seen {
                for s in 0..4 {
                    if c[s] != seen[s] {
                        self.until[s] = now + FLASH;
                    }
                }
            }
            self.seen = Some(c);
        }
        std::array::from_fn(|s| now < self.until[s])
    }

    /// Takes the player's counts (after the frame's sync) for the next [`SectionLeds::paint`].
    pub fn take_counts(&mut self, counts: [u64; 4]) {
        self.counts = Some(counts);
    }

    /// What the last frame drew (`None`: hidden).
    pub fn shown(&self) -> Option<[bool; 4]> {
        self.shown
    }

    /// Draws the four LEDs over the panel at `view` when `visible`, else nothing, from the
    /// counts taken last ([`SectionLeds::take_counts`]).
    pub fn paint(&mut self, ui: &mut Ui, view: &View, theme: Theme, visible: bool, now: f64) {
        let counts = self.counts.take();
        let lit = self.update(counts, now);
        if !visible {
            self.shown = None;
            return;
        }
        for (s, &on) in lit.iter().enumerate() {
            let (x, y, w, h) = rect(theme, s);
            let part = if on { PART_ON } else { PART_OFF };
            crate::app::paint_part(ui, part, view.rect(x, y, w, h));
        }
        self.shown = Some(lit);
        if lit.iter().any(|&l| l) {
            // to go dark again without other input
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(FLASH));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_count_lights_its_section_for_the_flash() {
        let mut l = SectionLeds::default();
        assert_eq!(
            l.update(Some([5, 0, 0, 0]), 0.0),
            [false; 4],
            "first counts: nothing"
        );
        assert_eq!(
            l.update(Some([5, 0, 1, 0]), 1.0),
            [false, false, true, false]
        );
        assert_eq!(
            l.update(Some([5, 0, 1, 0]), 1.0 + FLASH / 2.0),
            [false, false, true, false]
        );
        assert_eq!(l.update(Some([5, 0, 1, 0]), 1.0 + FLASH), [false; 4]);
        assert_eq!(l.update(None, 2.0), [false; 4]);
        assert_eq!(l.update(Some([6, 1, 1, 1]), 3.0), [true, true, false, true]);
    }

    /// Each LED lies inside its section's pattern strip (`patternN.bg`, x 16..86) and covers no
    /// control of the skin's table. The classic table's pattern and bank `grid`/`pick` rows are
    /// the original's hit rectangles, which reach past the drawn buttons into the label row
    /// (bank y 108..138 over buttons drawn from about 116): the LED is drawn there, not hit, so
    /// those are left out for the classic skin only.
    #[test]
    fn the_leds_cover_no_control_on_either_skin() {
        let overlaps = |a: (f32, f32, f32, f32), c: &crate::skin::Ctl| {
            a.0 < c.x + c.w && c.x < a.0 + a.2 && a.1 < c.y + c.h && c.y < a.1 + a.3
        };
        let tables = [
            (Theme::Modern, crate::layout::LAYOUT_TSV, &[][..]),
            (
                Theme::Classic,
                crate::skin::classic::CLASSIC_TSV,
                &["grid", "pick"][..],
            ),
        ];
        for (theme, tsv, hit_only) in tables {
            let rows = crate::skin::table::parse(tsv).unwrap();
            for s in 0..4 {
                let r = rect(theme, s);
                let top = 50.0 + ROW * s as f32;
                assert!(
                    r.0 >= 16.0 && r.0 + r.2 <= 86.0,
                    "{theme:?} {s}: in the strip"
                );
                assert!(
                    r.1 >= top && r.1 + r.3 <= top + ROW,
                    "{theme:?} {s}: in the row"
                );
                for c in rows
                    .iter()
                    .filter(|c| crate::skin::table::is_control(&c.kind))
                {
                    if hit_only.contains(&c.kind.as_str()) {
                        continue;
                    }
                    assert!(!overlaps(r, c), "{theme:?} section {s} covers {}", c.id);
                }
            }
        }
    }
}
