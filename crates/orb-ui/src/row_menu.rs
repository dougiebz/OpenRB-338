//! The pattern grids' right-click menu (this fork's addition): a right click on a row of any
//! pattern grid (the small editor windows, the ReBorn grids, the full-size editor) opens a menu
//! for that row and its pattern.
//!
//! - A drum row (808 or 909, AC included): Generate this row in the Generate menu's style, Clear
//!   it, Fill it (every step, every 2nd, every 4th, the offbeats), Shift it left or right; on the
//!   909 also a flam on the clicked step.
//! - A 303's piano roll or flag row: Clear that flag row (Up, Down, Accent, Slide), Transpose Up
//!   and Down (a semitone), Randomize 303 Pattern.
//! - Every grid: Generate Pattern (the style), Copy, Paste and Clear Pattern.
//!
//! The menu returns a [`RowCmd`]; [`App::row_cmd`] runs it on the row's pattern with one write
//! through `App::write_pattern` (heard, the song modified, undone by Edit > Undo). A right click
//! no longer edits the cell under it (the grids take the primary button only).

use egui::{Id, Pos2, Rect, Sense, Ui};

use crate::app::App;
use crate::drum_editor::{AC, CH909, Machine, OH909};
use crate::pattern_editor::Flag;

/// Where the right click was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// A 303's piano roll.
    Notes,
    /// A 303's flag row.
    Flag(Flag),
    /// A drum machine's row (`column` 0 is AC) at step `step`.
    Drum { column: usize, step: usize },
}

/// A command of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowCmd {
    GeneratePattern,
    Randomize303,
    CopyPattern,
    PastePattern,
    ClearPattern,
    /// Back (false) or Forward (true) in the row's generator history.
    GenStep(bool),
    /// Clear a 303 flag row on every step.
    ClearFlag(Flag),
    /// A 303 pattern a semitone down (false) or up (true).
    Transpose(bool),
    /// A drum row: a new row in the Generate menu's style, the rest of the pattern kept.
    GenerateLane(usize),
    ClearLane(usize),
    /// Hits on the steps `offset`, `offset + every`, ... and none elsewhere.
    FillLane {
        column: usize,
        every: usize,
        offset: usize,
    },
    ShiftLane {
        column: usize,
        right: bool,
    },
    /// The pattern library ([`crate::library`]).
    Library(crate::library::LibCmd),
    /// The 909: a flam on or off at a step.
    Flam {
        column: usize,
        step: usize,
    },
}

/// What the menu shows besides the target: the row, the style's name, the drum rows' names by
/// step byte (index 0 is AC).
pub struct MenuInfo {
    pub row: usize,
    pub style: String,
    pub lanes: [String; 12],
    /// The generator history's place for the row ([`crate::gen_history`]).
    pub history: Option<(usize, usize)>,
    /// The pattern library: the row's last library pattern (1-based) and the patterns of the
    /// row's device; `None` when there is no library yet.
    pub library: Option<(Option<usize>, usize)>,
}

impl MenuInfo {
    /// The menu's information for row `r` of `app`.
    pub fn of(app: &App, r: usize) -> Self {
        let style = crate::stylegen::styles()[app.gen_style].name.clone();
        let mut lanes: [String; 12] = Default::default();
        lanes[AC] = "AC".into();
        if let Some(m) = Machine::of_row(r) {
            for (i, l) in m.labels(&app.panel).iter().enumerate() {
                lanes[i + 1] = (*l).into();
            }
        }
        Self {
            row: r,
            style,
            lanes,
            history: app.gen_history[r.min(3)].position(),
            library: app.lib.lib.as_ref().map(|l| {
                let d = crate::library::device_of_row(r);
                (app.lib.pos[r.min(3)].map(|i| i + 1), l.patterns[d].count())
            }),
        }
    }
}

/// The right-click menu of the grid at `rect` (interacted with as `id`, the grid's own id):
/// `target_at` maps the click to its target. A command chosen goes into `out`.
pub fn attach(
    ui: &Ui,
    id: Id,
    rect: Rect,
    target_at: impl Fn(Pos2) -> Option<Target>,
    info: &MenuInfo,
    out: &mut Option<RowCmd>,
) {
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let key = id.with("row_menu_target");
    if resp.secondary_clicked()
        && let Some(t) = resp.interact_pointer_pos().and_then(&target_at)
    {
        ui.data_mut(|d| d.insert_temp(key, t));
    }
    resp.context_menu(|ui| {
        if let Some(t) = ui.data(|d| d.get_temp::<Target>(key)) {
            menu(ui, t, info, out);
        }
    });
}

/// The items of the menu for `t`.
pub fn menu(ui: &mut Ui, t: Target, info: &MenuInfo, out: &mut Option<RowCmd>) {
    let mut item = |ui: &mut Ui, text: String, c: RowCmd| {
        if ui.button(text).clicked() {
            *out = Some(c);
            ui.close();
        }
    };
    match t {
        Target::Drum { column, step } => {
            let name = &info.lanes[column.min(11)];
            item(
                ui,
                format!("Generate {name} Row ({})", info.style),
                RowCmd::GenerateLane(column),
            );
            item(ui, format!("Clear {name} Row"), RowCmd::ClearLane(column));
            ui.menu_button(format!("Fill {name} Row"), |ui| {
                for (text, every, offset) in [
                    ("Every Step", 1, 0),
                    ("Every 2nd Step", 2, 0),
                    ("Every 4th Step (on the beat)", 4, 0),
                    ("Offbeats", 4, 2),
                ] {
                    item(
                        ui,
                        text.into(),
                        RowCmd::FillLane {
                            column,
                            every,
                            offset,
                        },
                    );
                }
            });
            item(
                ui,
                format!("Shift {name} Row Left"),
                RowCmd::ShiftLane {
                    column,
                    right: false,
                },
            );
            item(
                ui,
                format!("Shift {name} Row Right"),
                RowCmd::ShiftLane {
                    column,
                    right: true,
                },
            );
            if info.row == 3 && column != AC {
                item(
                    ui,
                    format!("Flam on Step {}", step + 1),
                    RowCmd::Flam { column, step },
                );
            }
        }
        Target::Notes | Target::Flag(_) => {
            if let Target::Flag(f) = t {
                item(ui, format!("Clear {} Row", f.label()), RowCmd::ClearFlag(f));
            } else {
                item(
                    ui,
                    "Clear Accent Row".into(),
                    RowCmd::ClearFlag(Flag::Accent),
                );
                item(ui, "Clear Slide Row".into(), RowCmd::ClearFlag(Flag::Slide));
            }
            item(ui, "Transpose Up".into(), RowCmd::Transpose(true));
            item(ui, "Transpose Down".into(), RowCmd::Transpose(false));
            item(ui, "Randomize 303 Pattern".into(), RowCmd::Randomize303);
        }
    }
    ui.separator();
    item(
        ui,
        format!("Generate Pattern ({})", info.style),
        RowCmd::GeneratePattern,
    );
    if let Some((n, of)) = info.history {
        ui.add_enabled_ui(n > 1, |ui| {
            item(
                ui,
                format!("Previous Generated ({n} of {of})"),
                RowCmd::GenStep(false),
            );
        });
        ui.add_enabled_ui(n < of, |ui| {
            item(ui, "Next Generated".into(), RowCmd::GenStep(true));
        });
    }
    {
        use crate::library::{LibCmd, group};
        match info.library {
            Some((pos, n)) if n > 0 => {
                ui.menu_button(format!("Library ({} patterns)", group(n)), |ui| {
                    item(
                        ui,
                        "Matching Library Pattern (key, tempo)".into(),
                        RowCmd::Library(LibCmd::MatchingPattern),
                    );
                    item(
                        ui,
                        "Random Library Pattern".into(),
                        RowCmd::Library(LibCmd::RandomPattern),
                    );
                    let at = pos.map_or(String::new(), |i| {
                        format!(" ({} of {})", group(i), group(n))
                    });
                    item(
                        ui,
                        format!("Previous Library Pattern{at}"),
                        RowCmd::Library(LibCmd::StepPattern(false)),
                    );
                    item(
                        ui,
                        "Next Library Pattern".into(),
                        RowCmd::Library(LibCmd::StepPattern(true)),
                    );
                    ui.separator();
                    ui.add_enabled_ui(pos.is_some(), |ui| {
                        item(
                            ui,
                            "Sound of This Pattern's Song".into(),
                            RowCmd::Library(LibCmd::PatternSound),
                        );
                    });
                    item(
                        ui,
                        "Random Library Sound".into(),
                        RowCmd::Library(LibCmd::RandomSound),
                    );
                    ui.separator();
                    item(
                        ui,
                        "Pattern Library...".into(),
                        RowCmd::Library(LibCmd::Open),
                    );
                });
            }
            _ => item(
                ui,
                "Pattern Library...".into(),
                RowCmd::Library(LibCmd::Open),
            ),
        }
    }
    item(ui, "Copy Pattern".into(), RowCmd::CopyPattern);
    item(ui, "Paste Pattern".into(), RowCmd::PastePattern);
    item(ui, "Clear Pattern".into(), RowCmd::ClearPattern);
}

/// The step bytes of drum step `s`, instrument `column`.
fn at(s: usize, column: usize) -> usize {
    2 + 12 * s + column
}

/// The length of a pattern's bytes, 1..=16.
fn len_of(b: &[u8]) -> usize {
    (b[1] as usize).clamp(1, 16)
}

/// `b` (a drum pattern) with row `column` emptied.
pub fn lane_cleared(b: &[u8], column: usize) -> Vec<u8> {
    let mut out = b.to_vec();
    for s in 0..16 {
        out[at(s, column)] = 0;
    }
    out
}

/// The value a hit of row `column` writes: 1 on the 808; on the 909 2 for AC, else 1 (low).
fn hit_value(tr909: bool, column: usize) -> u8 {
    if tr909 && column == AC { 2 } else { 1 }
}

/// `b` with row `column` holding hits on the steps `offset`, `offset + every`, ... inside the
/// pattern's length and nothing elsewhere; on the 909 a hi-hat hit clears the other hat there.
pub fn lane_filled(b: &[u8], tr909: bool, column: usize, every: usize, offset: usize) -> Vec<u8> {
    let mut out = lane_cleared(b, column);
    let v = hit_value(tr909, column);
    for s in (offset..len_of(b)).step_by(every.max(1)) {
        out[at(s, column)] = v;
        if tr909 && (column == CH909 || column == OH909) {
            out[at(s, CH909 + OH909 - column)] = 0;
        }
    }
    out
}

/// `b` with row `column` turned by one step inside the pattern's length (the last step comes
/// round to the first going right).
pub fn lane_shifted(b: &[u8], column: usize, right: bool) -> Vec<u8> {
    let len = len_of(b);
    let mut out = b.to_vec();
    for s in 0..len {
        let from = if right {
            (s + len - 1) % len
        } else {
            (s + 1) % len
        };
        out[at(s, column)] = b[at(from, column)];
    }
    out
}

/// `b` with row `column` taken from `src` (another drum pattern) inside `b`'s length; on the
/// 909 a hi-hat hit clears the other hat there.
pub fn lane_from(b: &[u8], src: &[u8], tr909: bool, column: usize) -> Vec<u8> {
    let mut out = lane_cleared(b, column);
    for s in 0..len_of(b) {
        let v = src[at(s, column)];
        out[at(s, column)] = v;
        if tr909 && v != 0 && (column == CH909 || column == OH909) {
            out[at(s, CH909 + OH909 - column)] = 0;
        }
    }
    out
}

/// `b` (a 303 pattern) with flag `f` off on every step.
pub fn flag_cleared(b: &[u8], f: Flag) -> Vec<u8> {
    let mut out = b.to_vec();
    for s in 0..16 {
        out[2 + 6 * s + f.field()] = 0;
    }
    out
}

impl App {
    /// Runs the menu's command `c` on pattern `p` of row `r`.
    pub fn row_cmd(&mut self, r: usize, p: u8, c: RowCmd) {
        let Some(link) = &self.link else {
            return;
        };
        let b = link.pattern(r, p).to_vec();
        let tr909 = r == 3;
        let style = &crate::stylegen::styles()[self.gen_style];
        let (bytes, what): (Vec<u8>, &'static str) = match c {
            RowCmd::GeneratePattern => {
                let shuffle = crate::stylegen::shuffle_flag(style, &mut self.rng);
                let bytes = crate::menu::gen_row(style, r, shuffle, &mut self.rng);
                (bytes, "Generate Pattern")
            }
            RowCmd::Randomize303 => {
                if r < 2 {
                    self.randomize_303_at(r, p);
                }
                return;
            }
            RowCmd::CopyPattern => {
                self.copy_pattern_at(r, p, false);
                return;
            }
            RowCmd::PastePattern => {
                self.paste_pattern_at(r, p);
                return;
            }
            RowCmd::ClearPattern => {
                self.clear_pattern_at(r, p);
                return;
            }
            RowCmd::GenStep(forward) => {
                self.gen_step(r, p, forward);
                return;
            }
            RowCmd::Library(lc) => {
                self.library_cmd(r, p, lc);
                return;
            }
            RowCmd::ClearFlag(f) if r < 2 => (flag_cleared(&b, f), "Clear Row"),
            RowCmd::Transpose(up) if r < 2 => (
                crate::pattern_editor::transposed(&b, up),
                "Transpose Pattern",
            ),
            RowCmd::GenerateLane(column) if r >= 2 => {
                let src = crate::stylegen::gen_drums(style, tr909, b[0] != 0, &mut self.rng);
                (lane_from(&b, &src, tr909, column), "Generate Row")
            }
            RowCmd::ClearLane(column) if r >= 2 => (lane_cleared(&b, column), "Clear Row"),
            RowCmd::FillLane {
                column,
                every,
                offset,
            } if r >= 2 => (lane_filled(&b, tr909, column, every, offset), "Fill Row"),
            RowCmd::ShiftLane { column, right } if r >= 2 => {
                (lane_shifted(&b, column, right), "Shift Row")
            }
            RowCmd::Flam { column, step } if tr909 => {
                let v = if b[at(step, column)] == 3 { 0 } else { 3 };
                (Machine::Tr909.put(&b, step, column, v), "Flam")
            }
            _ => return,
        };
        if c == RowCmd::GeneratePattern {
            self.gen_write(r, p, bytes, what);
        } else {
            self.write_pattern(r, p, &bytes, what);
        }
        self.status = Some(format!("{}: {what}", crate::menu::ROW_NAMES[r]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drums() -> Vec<u8> {
        let mut b = vec![0u8; 194];
        b[1] = 16;
        b
    }

    #[test]
    fn fill_puts_hits_on_the_chosen_steps_only() {
        let mut b = drums();
        b[at(3, 1)] = 1;
        let f = lane_filled(&b, false, 1, 4, 0);
        let hits: Vec<usize> = (0..16).filter(|&s| f[at(s, 1)] != 0).collect();
        assert_eq!(hits, vec![0, 4, 8, 12]);
        let f = lane_filled(&b, true, AC, 4, 2);
        let hits: Vec<(usize, u8)> = (0..16)
            .filter(|&s| f[at(s, AC)] != 0)
            .map(|s| (s, f[at(s, AC)]))
            .collect();
        assert_eq!(hits, vec![(2, 2), (6, 2), (10, 2), (14, 2)]);
    }

    #[test]
    fn a_909_hat_row_fill_clears_the_other_hat() {
        let mut b = drums();
        for s in 0..16 {
            b[at(s, CH909)] = 1;
        }
        let f = lane_filled(&b, true, OH909, 4, 2);
        for s in [2, 6, 10, 14] {
            assert_eq!((f[at(s, OH909)], f[at(s, CH909)]), (1, 0));
        }
        assert_eq!(f[at(0, CH909)], 1);
    }

    #[test]
    fn shift_turns_the_row_inside_the_length() {
        let mut b = drums();
        b[1] = 8;
        b[at(7, 2)] = 1;
        let r = lane_shifted(&b, 2, true);
        assert_eq!(r[at(0, 2)], 1, "the last step comes round");
        assert_eq!(r[at(7, 2)], 0);
        let l = lane_shifted(&r, 2, false);
        assert_eq!(l, b);
    }

    #[test]
    fn a_row_from_another_pattern_leaves_the_rest() {
        let mut b = drums();
        b[at(0, 2)] = 1;
        let mut src = drums();
        src[at(4, 1)] = 2;
        src[at(5, 2)] = 1;
        let r = lane_from(&b, &src, true, 1);
        assert_eq!(r[at(4, 1)], 2);
        assert_eq!(r[at(0, 2)], 1, "the other rows stay");
        assert_eq!(r[at(5, 2)], 0);
    }

    #[test]
    fn clearing_a_flag_row_keeps_the_notes() {
        let mut b = vec![0, 16];
        for _ in 0..16 {
            b.extend([5, 1, 1, 0, 0, 0]);
        }
        let c = flag_cleared(&b, Flag::Accent);
        for s in 0..16 {
            assert_eq!(&c[2 + 6 * s..2 + 6 * s + 6], &[5, 1, 0, 0, 0, 0]);
        }
    }
}
