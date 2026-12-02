//! The generator's history (this fork's addition): every pattern the Generate commands make
//! for a row is kept, the last [`KEEP`] per row, so a good one is never lost to the next
//! Generate. Back and Forward (the Generate menu, the full-size editor's arrows, the grids'
//! right-click menu) write the kept pattern before or after the one shown into the row's
//! selected pattern, one write with Undo, as Generate's.
//!
//! The history keeps patterns only, not the sound Generate All Four Rows sets, and lives as long
//! as the window (it is not saved).

use crate::app::App;

/// The patterns kept per row.
pub const KEEP: usize = 20;

/// One row's kept patterns, oldest first, and the one shown.
#[derive(Clone, Debug, Default)]
pub struct History {
    items: Vec<Vec<u8>>,
    at: usize,
}

impl History {
    /// A new result: kept at the end (the oldest goes past [`KEEP`]), and shown.
    pub fn push(&mut self, bytes: Vec<u8>) {
        self.items.push(bytes);
        if self.items.len() > KEEP {
            self.items.remove(0);
        }
        self.at = self.items.len() - 1;
    }

    /// The result before the one shown, now shown; `None` at the first.
    pub fn back(&mut self) -> Option<&[u8]> {
        if self.items.is_empty() || self.at == 0 {
            return None;
        }
        self.at -= 1;
        Some(&self.items[self.at])
    }

    /// The result after the one shown, now shown; `None` at the last.
    pub fn forward(&mut self) -> Option<&[u8]> {
        if self.at + 1 >= self.items.len() {
            return None;
        }
        self.at += 1;
        Some(&self.items[self.at])
    }

    /// The shown result's place, counted from 1, and how many are kept; `None` when empty.
    pub fn position(&self) -> Option<(usize, usize)> {
        (!self.items.is_empty()).then(|| (self.at + 1, self.items.len()))
    }

    pub fn can_back(&self) -> bool {
        !self.items.is_empty() && self.at > 0
    }

    pub fn can_forward(&self) -> bool {
        self.at + 1 < self.items.len()
    }
}

impl App {
    /// Writes a generated pattern into pattern `p` of row `r` for the command `what` and keeps
    /// it in the row's history.
    pub(crate) fn gen_write(&mut self, r: usize, p: u8, bytes: Vec<u8>, what: &'static str) {
        self.write_pattern(r, p, &bytes, what);
        self.gen_history[r.min(3)].push(bytes);
    }

    /// Back (`forward` false) or Forward in row `r`'s history: the kept pattern written into
    /// pattern `p`. Nothing at either end.
    pub fn gen_step(&mut self, r: usize, p: u8, forward: bool) {
        let h = &mut self.gen_history[r.min(3)];
        let bytes = if forward { h.forward() } else { h.back() };
        let Some(bytes) = bytes.map(|b| b.to_vec()) else {
            return;
        };
        let what = if forward {
            "Next Generated"
        } else {
            "Previous Generated"
        };
        self.write_pattern(r, p, &bytes, what);
        if let Some((n, of)) = self.gen_history[r.min(3)].position() {
            self.status = Some(format!(
                "{}: generated {n} of {of}",
                crate::menu::ROW_NAMES[r]
            ));
        }
    }

    /// [`App::gen_step`] on the target pattern ([`App::pattern_target`]).
    pub fn gen_step_target(&mut self, forward: bool) {
        if let Some((r, p)) = self.pattern_target() {
            self.gen_step(r, p, forward);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_walk_the_kept_results() {
        let mut h = History::default();
        assert_eq!(h.position(), None);
        assert!(h.back().is_none() && h.forward().is_none());
        for i in 0..3u8 {
            h.push(vec![i]);
        }
        assert_eq!(h.position(), Some((3, 3)));
        assert_eq!(h.back(), Some(&[1u8][..]));
        assert_eq!(h.back(), Some(&[0u8][..]));
        assert!(h.back().is_none());
        assert_eq!(h.forward(), Some(&[1u8][..]));
        // a new result goes at the end and is shown; nothing is dropped
        h.push(vec![9]);
        assert_eq!(h.position(), Some((4, 4)));
        assert_eq!(h.back(), Some(&[2u8][..]));
    }

    #[test]
    fn only_the_last_twenty_are_kept() {
        let mut h = History::default();
        for i in 0..25u8 {
            h.push(vec![i]);
        }
        assert_eq!(h.position(), Some((KEEP, KEEP)));
        let mut first = None;
        while let Some(b) = h.back() {
            first = Some(b[0]);
        }
        assert_eq!(first, Some(5), "the oldest five went");
    }
}
