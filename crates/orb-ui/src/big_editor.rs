//! The full-size pattern editor (this fork's addition): one large window, Edit > Full-Size
//! Pattern Editor, that opens over the whole panel and edits the selected pattern of a row
//! picked with its tabs (303-1, 303-2, 808, 909).
//!
//! - The 303s: a piano roll of the 303's whole range, the C an octave down to the C two octaves up
//!   (37 pitches: the note byte with the Down or Up flag, `docs/RBS42.txt`), over the 16 steps,
//!   then the Accent and Slide rows. A click on a free cell puts a note there (Up or Down set from
//!   its octave); a click on a note makes the step a rest; a drag goes on doing what the first
//!   click did, step by step. A slide shows as the note joined to the next.
//! - The 808 and 909: the drum grid of the small editors at full size (11 instruments and AC). On
//!   the 909 a click cycles off, low, high; Ctrl/Cmd+Alt and a click puts or takes away a flam (the
//!   original's).
//! - A right click on any row opens its menu ([`crate::row_menu`]): Generate, Clear or Fill the
//!   row; Generate, Copy, Paste or Clear the pattern.
//!
//! The header holds the bank and pattern buttons, Length, Shuffle, Shift, Transpose (303s),
//! Clear and Generate (the Generate menu's chosen style). Every change goes through the small
//! editors' own commands and writes ([`App::editor_act`], [`App::drum_editor_act`],
//! `App::editor_edit`), so it is heard, marks the song modified, shows on the panel and in the
//! other editors, is undone by Edit > Undo, and a drag is one change.

use egui::{Color32, Context, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::app::App;
use crate::drum_editor::{AC, DRUMS, DrumAct, Entry, Machine, cell};
use crate::editor_frame::STEPS;
use crate::palette::{AMBER, BG, INK, SLATE_DARK, SLATE_LINE};
use crate::pattern_editor::{Act, Flag};
use crate::row_menu::Target;

/// The window's title.
pub const TITLE: &str = "Pattern Editor";
/// The Edit menu's item.
pub const MENU_ITEM: &str = "Full-Size Pattern Editor";

/// The piano roll's pitches as semitones from the 303's C: -12 (the C an octave down, Down)
/// to 24 (the C two octaves up, Up).
pub const LOW: i32 = -12;
pub const HIGH: i32 = 24;
/// The piano roll's rows.
pub const PITCH_ROWS: usize = (HIGH - LOW + 1) as usize;

/// The label column and the header's height, in points.
const KEYS_W: f32 = 54.0;
const GAP_H: f32 = 8.0;
/// The least height of a row, in points (the window scrolls below it).
const MIN_ROW_H: f32 = 10.0;

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
const BLACK_KEY: [bool; 12] = [
    false, true, false, true, false, false, true, false, true, false, true, false,
];
const ACCENT: Color32 = Color32::from_rgb(0xff, 0x4a, 0x36);
const ROW_WHITE: Color32 = Color32::from_rgb(0x24, 0x2a, 0x32);
const ROW_BLACK: Color32 = Color32::from_rgb(0x18, 0x1c, 0x22);

/// The window's state.
#[derive(Debug, Default)]
pub struct BigEditor {
    pub open: bool,
    /// The row the tabs show: 0, 1 the 303s, 2 the 808, 3 the 909.
    pub row: usize,
    drag: Option<Drag>,
    /// Whether the primary button was down over a grid on the last frame.
    was_down: bool,
}

/// What a drag on the piano roll goes on doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Drag {
    /// Put notes at the pitch under the mouse, step by step.
    Notes,
    /// Make the steps under the mouse rests.
    Rests,
    /// A flag row's or a drum cell's drag: the small editors' own.
    Editor,
}

/// What the window asks for, run by [`App::big_act`] (tests drive it too).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BigAct {
    /// Show row `0..=3`.
    Row(usize),
    /// The mouse went down on the piano roll at step `step`, pitch `semi` (LOW..=HIGH).
    NoteDown {
        step: usize,
        semi: i32,
    },
    /// The held mouse is over step `step`, pitch `semi`.
    NoteMove {
        step: usize,
        semi: i32,
    },
    /// The mouse went down on a 303 flag row.
    FlagDown {
        flag: Flag,
        step: usize,
    },
    FlagMove {
        step: usize,
    },
    /// The mouse went down on a drum cell (`column` 0 is AC); `flam`: a right click.
    CellDown {
        column: usize,
        step: usize,
        flam: bool,
    },
    CellMove {
        step: usize,
    },
    /// The mouse went up.
    Release,
    /// A command of the right-click menu ([`crate::row_menu`]).
    Menu(crate::row_menu::RowCmd),
    /// Back (false) or Forward (true) in the row's generator history.
    GenStep(bool),
    /// Generate a pattern of the Generate menu's style into the row's pattern.
    Generate,
}

/// The pitch of step `s` of the 303 pattern `b` (98 bytes) as semitones from C, Up and Down
/// counted; `None` for a rest.
pub fn semi_of(b: &[u8], s: usize) -> Option<i32> {
    let st = &b[2 + 6 * s..2 + 6 * s + 6];
    (st[5] == 0).then(|| st[0] as i32 + 12 * st[3] as i32 - 12 * st[4] as i32)
}

/// `b` with step `s` a note at `semi` (LOW..=HIGH): the note byte and Up or Down, no rest; its
/// accent and slide stay.
pub fn with_semi(b: &[u8], s: usize, semi: i32) -> Vec<u8> {
    let semi = semi.clamp(LOW, HIGH);
    let (note, up, down) = if semi > 12 {
        (semi - 12, 1, 0)
    } else if semi < 0 {
        (semi + 12, 0, 1)
    } else {
        (semi, 0, 0)
    };
    let mut out = b.to_vec();
    let i = 2 + 6 * s;
    out[i] = note as u8;
    out[i + 3] = up;
    out[i + 4] = down;
    out[i + 5] = 0;
    out
}

/// `b` with step `s` a rest (its note byte stays, its flags go, as the small editor's).
pub fn with_rest(b: &[u8], s: usize) -> Vec<u8> {
    let mut out = b.to_vec();
    let i = 2 + 6 * s;
    out[i + 1..i + 5].fill(0);
    out[i + 5] = 1;
    out
}

/// The name of pitch `semi`, with its octave (C1 the lowest, C4 the highest).
pub fn pitch_name(semi: i32) -> String {
    let n = semi - LOW;
    format!("{}{}", NOTE_NAMES[(n % 12) as usize], n / 12 + 1)
}

impl App {
    /// Edit > Full-Size Pattern Editor: opens the window on the focused row.
    /// Without a song yet (the start, before the song is open) it shows once there is one.
    pub fn open_big_editor(&mut self) {
        if !self.big_editor.open {
            self.big_editor.row = self.focused_editor().unwrap_or(self.panel.focus).min(3);
        }
        self.big_editor.open = true;
    }

    /// Runs `a` on the row the window shows.
    pub fn big_act(&mut self, a: BigAct) {
        if self.link.is_none() {
            return;
        }
        let r = self.big_editor.row;
        // the small editors' state follows the row's selected pattern: their commands edit it
        match Machine::of_row(r) {
            Some(m) => self.drum_follow(m),
            None => self.editor_follow(r),
        }
        match a {
            BigAct::Row(r) => self.big_editor.row = r.min(3),
            BigAct::NoteDown { step, semi } if r < 2 => {
                let p = self.panel.rows[r].pattern;
                let Some(b) = self.link.as_ref().map(|l| l.pattern(r, p).to_vec()) else {
                    return;
                };
                let erase = semi_of(&b, step) == Some(semi);
                self.big_editor.drag = Some(if erase { Drag::Rests } else { Drag::Notes });
                self.big_note(r, step, semi, erase, false);
            }
            BigAct::NoteMove { step, semi } if r < 2 => match self.big_editor.drag {
                Some(Drag::Notes) => self.big_note(r, step, semi, false, true),
                Some(Drag::Rests) => self.big_note(r, step, semi, true, true),
                _ => {}
            },
            BigAct::FlagDown { flag, step } if r < 2 => {
                self.big_editor.drag = Some(Drag::Editor);
                self.editor_act(r, Act::FlagDown { flag, step });
            }
            BigAct::FlagMove { step } if r < 2 => {
                if self.big_editor.drag == Some(Drag::Editor) {
                    self.editor_act(r, Act::FlagMove { step });
                }
            }
            BigAct::CellDown { column, step, flam } => {
                let Some(m) = Machine::of_row(r) else {
                    return;
                };
                self.big_editor.drag = Some(Drag::Editor);
                let entry = self.drum_editors[m.index()].entry;
                if flam && m == Machine::Tr909 {
                    self.drum_editor_act(m, DrumAct::Entry(Entry::Flam));
                }
                self.drum_editor_act(m, DrumAct::CellDown { column, step });
                if flam && m == Machine::Tr909 {
                    self.drum_editor_act(m, DrumAct::Entry(entry));
                }
            }
            BigAct::CellMove { step } => {
                if let (Some(m), Some(Drag::Editor)) = (Machine::of_row(r), self.big_editor.drag) {
                    self.drum_editor_act(m, DrumAct::CellMove { step });
                }
            }
            BigAct::Release => {
                if self.big_editor.drag.take() == Some(Drag::Editor) {
                    match Machine::of_row(r) {
                        Some(m) => self.drum_editor_act(m, DrumAct::Release),
                        None => self.editor_act(r, Act::Release),
                    }
                }
            }
            BigAct::Menu(c) => {
                let p = self.panel.rows[r].pattern;
                self.row_cmd(r, p, c);
            }
            BigAct::Generate => {
                let p = self.panel.rows[r].pattern;
                let style = &crate::stylegen::styles()[self.gen_style];
                let shuffle = crate::stylegen::shuffle_flag(style, &mut self.rng);
                let bytes = crate::menu::gen_row(style, r, shuffle, &mut self.rng);
                self.gen_write(r, p, bytes, "Generate Pattern");
            }
            BigAct::GenStep(forward) => {
                let p = self.panel.rows[r].pattern;
                self.gen_step(r, p, forward);
            }
            _ => {}
        }
    }

    /// Puts a note at `semi` on step `step` of 303 `r`'s pattern, or a rest with `rest`; with
    /// `keep` (a drag that wrote already) the Undo stays the drag's first.
    pub(crate) fn big_note(&mut self, r: usize, step: usize, semi: i32, rest: bool, keep: bool) {
        self.editor_edit(r, "Edit Pattern", keep, |b| {
            if rest {
                with_rest(b, step)
            } else {
                with_semi(b, step, semi)
            }
        });
    }

    /// Draws the window when it is open. Escape (not in a plugin's editor) and the close button
    /// close it.
    pub fn big_editor_ui(&mut self, ctx: &Context) {
        if !self.big_editor.open {
            return;
        }
        if self.link.is_none() {
            return;
        }
        if !self.is_plugin()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            self.big_editor.open = false;
            return;
        }
        let area = ctx.content_rect().shrink(6.0);
        let mut open = true;
        let mut acts = Vec::new();
        egui::Window::new(TITLE)
            .id(egui::Id::unique("orb_big_pattern_editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_rect(area)
            .min_size(vec2(480.0, 320.0))
            .max_size(area.size())
            .show(ctx, |ui| self.big_contents(ui, &mut acts));
        for a in acts {
            self.big_act(a);
        }
        if !open {
            if self.big_editor.drag.is_some() {
                self.big_act(BigAct::Release);
            }
            self.big_editor.open = false;
        }
    }

    fn big_contents(&mut self, ui: &mut Ui, acts: &mut Vec<BigAct>) {
        let r = self.big_editor.row;
        // the tabs
        ui.horizontal(|ui| {
            for (i, name) in crate::menu::ROW_NAMES.iter().enumerate() {
                if ui.selectable_label(r == i, *name).clicked() && r != i {
                    acts.push(BigAct::Row(i));
                }
            }
            ui.separator();
            let p = self.panel.rows[r].pattern;
            ui.label(format!("Pattern {}", crate::reborn::pattern_name(p)));
        });
        // the pattern buttons: bank A-D and 1-8, as the small editors'
        ui.horizontal(|ui| {
            let p = self.panel.rows[r].pattern;
            for bank in 0..4u8 {
                let t = ["A", "B", "C", "D"][bank as usize];
                if ui.selectable_label(p / 8 == bank, t).clicked() {
                    self.big_select(r, bank * 8 + p % 8);
                }
            }
            ui.separator();
            for n in 0..8u8 {
                if ui
                    .selectable_label(p % 8 == n, format!("{}", n + 1))
                    .clicked()
                {
                    self.big_select(r, p / 8 * 8 + n);
                }
            }
        });
        let bytes = {
            let link = self.link.as_ref().unwrap();
            link.pattern(r, self.panel.rows[r].pattern).to_vec()
        };
        let len = (bytes[1] as usize).clamp(1, STEPS);
        // the pattern commands
        ui.horizontal(|ui| {
            ui.label("Length");
            if ui.small_button("-").clicked() && len > 1 {
                self.big_cmd(r, Head::Length(len as u8 - 1));
            }
            ui.label(format!("{len}"));
            if ui.small_button("+").clicked() && len < STEPS {
                self.big_cmd(r, Head::Length(len as u8 + 1));
            }
            ui.separator();
            if ui.selectable_label(bytes[0] != 0, "Shuffle").clicked() {
                self.big_cmd(r, Head::Shuffle);
            }
            ui.separator();
            if ui.button("<< Shift").clicked() {
                self.big_cmd(r, Head::Shift(false));
            }
            if ui.button("Shift >>").clicked() {
                self.big_cmd(r, Head::Shift(true));
            }
            if r < 2 {
                if ui.button("Transpose -").clicked() {
                    self.editor_act(r, Act::Transpose { up: false });
                }
                if ui.button("Transpose +").clicked() {
                    self.editor_act(r, Act::Transpose { up: true });
                }
            }
            ui.separator();
            if ui.button("Clear").clicked() {
                self.big_cmd(r, Head::Clear);
            }
            let style = &crate::stylegen::styles()[self.gen_style];
            if ui
                .button(format!("Generate: {}", style.name))
                .on_hover_text("A new pattern in the Generate menu's chosen style.")
                .clicked()
            {
                acts.push(BigAct::Generate);
            }
            if ui
                .button("Save Groove")
                .on_hover_text("Keep all four rows' patterns and the whole sound (Grooves menu).")
                .clicked()
            {
                self.save_groove();
            }
            // the generator's history: back, the place, forward
            let h = &self.gen_history[r];
            let (back, fwd) = (h.can_back(), h.can_forward());
            let place = h.position();
            if ui
                .add_enabled(back, egui::Button::new("<"))
                .on_hover_text("The pattern generated before")
                .clicked()
            {
                acts.push(BigAct::GenStep(false));
            }
            if let Some((n, of)) = place {
                ui.label(format!("{n}/{of}"));
            }
            if ui
                .add_enabled(fwd, egui::Button::new(">"))
                .on_hover_text("The pattern generated after")
                .clicked()
            {
                acts.push(BigAct::GenStep(true));
            }
        });
        ui.separator();
        let bytes = {
            let link = self.link.as_ref().unwrap();
            link.pattern(r, self.panel.rows[r].pattern).to_vec()
        };
        match Machine::of_row(r) {
            None => self.big_roll(ui, r, &bytes, acts),
            Some(m) => self.big_drums(ui, m, &bytes, acts),
        }
    }

    /// Selects pattern `p` of row `r` (both modes), through the small editors' command.
    fn big_select(&mut self, r: usize, p: u8) {
        match Machine::of_row(r) {
            Some(m) => {
                self.drum_follow(m);
                self.drum_editor_act(m, DrumAct::Select(p));
            }
            None => {
                self.editor_follow(r);
                self.editor_act(r, Act::Select(p));
            }
        }
    }

    /// Runs a header command on row `r` through the small editors' commands.
    fn big_cmd(&mut self, r: usize, c: Head) {
        match Machine::of_row(r) {
            Some(m) => {
                self.drum_follow(m);
                let a = match c {
                    Head::Length(n) => DrumAct::Length { n, drag: false },
                    Head::Shuffle => DrumAct::Shuffle,
                    Head::Shift(right) => DrumAct::Shift { right },
                    Head::Clear => DrumAct::Clear,
                };
                self.drum_editor_act(m, a);
            }
            None => {
                self.editor_follow(r);
                let a = match c {
                    Head::Length(n) => Act::Length { n, drag: false },
                    Head::Shuffle => Act::Shuffle,
                    Head::Shift(right) => Act::Shift { right },
                    Head::Clear => Act::Clear,
                };
                self.editor_act(r, a);
            }
        }
    }

    /// The step the row plays while the song plays.
    fn big_playing(&self, r: usize) -> Option<usize> {
        match r {
            0 | 1 => self.panel.playing_step303[r],
            2 => self.panel.playing_step808,
            _ => self.panel.playing_step909,
        }
    }

    /// The 303's piano roll and flag rows.
    fn big_roll(&mut self, ui: &mut Ui, r: usize, b: &[u8], acts: &mut Vec<BigAct>) {
        let len = (b[1] as usize).clamp(1, STEPS);
        let avail = ui.available_size();
        let rows = PITCH_ROWS + 2;
        let row_h = ((avail.y - GAP_H) / rows as f32).max(MIN_ROW_H);
        let size = vec2(
            avail.x.max(KEYS_W + 16.0 * 16.0),
            row_h * rows as f32 + GAP_H,
        );
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let grid_x = rect.left() + KEYS_W;
        let col_w = (rect.right() - grid_x) / STEPS as f32;
        let roll = Rect::from_min_max(
            pos2(grid_x, rect.top()),
            pos2(rect.right(), rect.top() + row_h * PITCH_ROWS as f32),
        );
        let flags = Rect::from_min_max(
            pos2(grid_x, roll.bottom() + GAP_H),
            pos2(rect.right(), roll.bottom() + GAP_H + 2.0 * row_h),
        );
        let font = FontId::proportional((row_h * 0.7).clamp(8.0, 13.0));
        // the rows: the piano's keys at the left
        for i in 0..PITCH_ROWS {
            let semi = HIGH - i as i32;
            let y = roll.top() + i as f32 * row_h;
            let black = BLACK_KEY[(semi - LOW) as usize % 12];
            let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), row_h));
            painter.rect_filled(row, 0.0, if black { ROW_BLACK } else { ROW_WHITE });
            // a keyboard on its side: white keys the whole column, black keys over their left
            // part, with a line between two white keys
            let key = Rect::from_min_size(pos2(rect.left(), y), vec2(KEYS_W - 4.0, row_h));
            painter.rect_filled(key, 0.0, Color32::from_gray(0xd8));
            if black {
                let k = Rect::from_min_size(key.min, vec2(key.width() * 0.6, row_h));
                painter.rect_filled(
                    k.shrink2(vec2(0.0, 1.0)),
                    CornerRadius::same(2),
                    Color32::from_gray(0x16),
                );
            } else {
                painter.line_segment(
                    [key.left_bottom(), key.right_bottom()],
                    Stroke::new(1.0, Color32::from_gray(0x90)),
                );
            }
            if (semi - LOW) % 12 == 0 {
                painter.text(
                    key.left_center() + vec2(4.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    pitch_name(semi),
                    font.clone(),
                    Color32::from_gray(0x30),
                );
                painter.line_segment(
                    [pos2(grid_x, row.bottom()), pos2(rect.right(), row.bottom())],
                    Stroke::new(1.0, SLATE_LINE),
                );
            }
        }
        for (i, name) in ["Accent", "Slide"].iter().enumerate() {
            let y = flags.top() + i as f32 * row_h;
            let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), row_h));
            let fill = if i == 0 {
                crate::palette::CONTROL_ROW
            } else {
                crate::palette::CONTROL_ROW_ALT
            };
            painter.rect_filled(row, 0.0, fill);
            crate::editor_frame::control_edge(&painter, row);
            painter.text(
                pos2(rect.left() + 7.0, row.center().y),
                egui::Align2::LEFT_CENTER,
                *name,
                font.clone(),
                crate::palette::CONTROL_INK,
            );
        }
        painter.line_segment(
            [
                pos2(rect.left(), flags.top() - GAP_H / 2.0),
                pos2(rect.right(), flags.top() - GAP_H / 2.0),
            ],
            Stroke::new(2.0, crate::palette::CONTROL_EDGE),
        );
        paint_steps(&painter, roll.union(flags), col_w, len, self.big_playing(r));
        // the notes
        for s in 0..STEPS {
            let Some(semi) = semi_of(b, s) else {
                continue;
            };
            let i = (HIGH - semi.clamp(LOW, HIGH)) as f32;
            let x0 = grid_x + s as f32 * col_w;
            let st = &b[2 + 6 * s..2 + 6 * s + 6];
            let slide = st[1] != 0;
            let accent = st[2] != 0;
            let w = if slide { col_w } else { col_w - 3.0 };
            let note = Rect::from_min_size(
                pos2(x0 + 1.5, roll.top() + i * row_h + 1.0),
                vec2(w, row_h - 2.0),
            );
            let past = s >= len;
            painter.rect_filled(
                note,
                CornerRadius::same(3),
                fade(if accent { ACCENT } else { AMBER }, past),
            );
            if slide && let Some(next) = semi_of(b, (s + 1) % len) {
                let j = (HIGH - next.clamp(LOW, HIGH)) as f32;
                let a = pos2(note.right(), note.center().y);
                let c = pos2(note.right() + 3.0, roll.top() + (j + 0.5) * row_h);
                painter.line_segment([a, c], Stroke::new(2.0, fade(AMBER, past)));
            }
            for (fi, on) in [accent, slide].into_iter().enumerate() {
                if on {
                    let c = Rect::from_min_size(
                        pos2(x0, flags.top() + fi as f32 * row_h),
                        vec2(col_w, row_h),
                    );
                    painter.rect_filled(
                        c.shrink(3.0),
                        CornerRadius::same(2),
                        fade(
                            if fi == 0 {
                                ACCENT
                            } else {
                                crate::palette::SLIDE_CELL
                            },
                            past,
                        ),
                    );
                }
            }
        }
        // the mouse
        let down = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        let pos = ui.input(|i| i.pointer.interact_pos());
        if let Some(p) = pos {
            let step = ((p.x - grid_x) / col_w).floor();
            let in_steps = step >= 0.0 && (step as usize) < STEPS;
            let step = step.clamp(0.0, 15.0) as usize;
            if down && !self.big_editor.was_down && in_steps {
                if roll.contains(p) {
                    let i = ((p.y - roll.top()) / row_h).floor() as i32;
                    acts.push(BigAct::NoteDown {
                        step,
                        semi: HIGH - i,
                    });
                } else if flags.contains(p) {
                    let flag = if p.y < flags.top() + row_h {
                        Flag::Accent
                    } else {
                        Flag::Slide
                    };
                    acts.push(BigAct::FlagDown { flag, step });
                }
            } else if down && self.big_editor.was_down {
                let i = ((p.y - roll.top()) / row_h)
                    .floor()
                    .clamp(0.0, PITCH_ROWS as f32 - 1.0) as i32;
                acts.push(BigAct::NoteMove {
                    step,
                    semi: HIGH - i,
                });
                acts.push(BigAct::FlagMove { step });
            }
        }
        if !down && self.big_editor.was_down {
            acts.push(BigAct::Release);
        }
        self.big_editor.was_down = down;
        let info = crate::row_menu::MenuInfo::of(self, r);
        let mut menu = None;
        let target = |p: Pos2| {
            if roll.contains(p) {
                Some(Target::Notes)
            } else if flags.contains(p) {
                Some(Target::Flag(if p.y < flags.top() + row_h {
                    Flag::Accent
                } else {
                    Flag::Slide
                }))
            } else {
                None
            }
        };
        crate::row_menu::attach(ui, resp.id, rect, target, &info, &mut menu);
        if let Some(c) = menu {
            acts.push(BigAct::Menu(c));
        }
        if let Some(p) = resp.hover_pos()
            && roll.contains(p)
        {
            let i = ((p.y - roll.top()) / row_h).floor() as i32;
            resp.on_hover_text_at_pointer(pitch_name(HIGH - i));
        }
    }

    /// A drum machine's grid: its 11 instruments, then AC.
    fn big_drums(&mut self, ui: &mut Ui, m: Machine, b: &[u8], acts: &mut Vec<BigAct>) {
        let len = (b[1] as usize).clamp(1, STEPS);
        let labels = m.labels(&self.panel);
        let avail = ui.available_size();
        let rows = DRUMS + 1;
        let row_h = ((avail.y - GAP_H) / rows as f32).clamp(MIN_ROW_H, 48.0);
        let size = vec2(
            avail.x.max(KEYS_W + 16.0 * 16.0),
            row_h * rows as f32 + GAP_H,
        );
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let grid_x = rect.left() + KEYS_W;
        let col_w = (rect.right() - grid_x) / STEPS as f32;
        let font = FontId::proportional((row_h * 0.45).clamp(9.0, 16.0));
        // the row of grid row `i` (0..=11): the drums top to bottom, then AC below a gap
        let row_y = |i: usize| rect.top() + i as f32 * row_h + if i == DRUMS { GAP_H } else { 0.0 };
        let column = |i: usize| if i == DRUMS { AC } else { i + 1 };
        for i in 0..rows {
            let y = row_y(i);
            let row = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), row_h));
            // this fork: the AC row is a control lane, in violet
            let control = i == DRUMS;
            let fill = match (control, i % 2 == 0) {
                (true, _) => crate::palette::CONTROL_ROW,
                (false, true) => SLATE_DARK,
                (false, false) => BG,
            };
            painter.rect_filled(row, 0.0, fill);
            if control {
                crate::editor_frame::control_edge(&painter, row);
                let y = row.top() - GAP_H / 2.0;
                painter.line_segment(
                    [pos2(rect.left(), y), pos2(rect.right(), y)],
                    Stroke::new(2.0, crate::palette::CONTROL_EDGE),
                );
            }
            let label = labels.get(i).copied().unwrap_or("AC");
            painter.text(
                pos2(rect.left() + 7.0, row.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font.clone(),
                if control {
                    crate::palette::CONTROL_INK
                } else {
                    INK
                },
            );
        }
        let whole = Rect::from_min_max(
            pos2(grid_x, rect.top()),
            pos2(rect.right(), row_y(DRUMS) + row_h),
        );
        paint_steps(&painter, whole, col_w, len, self.big_playing(m.row()));
        for i in 0..rows {
            for s in 0..STEPS {
                let v = cell(b, s, column(i));
                if let Some(c) = m.color(v) {
                    let c = if i == DRUMS { ACCENT } else { c };
                    let r = Rect::from_min_size(
                        pos2(grid_x + s as f32 * col_w, row_y(i)),
                        vec2(col_w, row_h),
                    );
                    painter.rect_filled(r.shrink(3.0), CornerRadius::same(3), fade(c, s >= len));
                }
            }
        }
        // the mouse: a row by its band (the AC row below the gap)
        let at = |p: Pos2| -> Option<(usize, usize)> {
            let s = ((p.x - grid_x) / col_w).floor();
            if s < 0.0 || s as usize >= STEPS {
                return None;
            }
            (0..rows)
                .find(|&i| p.y >= row_y(i) && p.y < row_y(i) + row_h)
                .map(|i| (s as usize, column(i)))
        };
        let pos = ui.input(|i| i.pointer.interact_pos());
        let down = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        if let Some(p) = pos {
            if down && !self.big_editor.was_down {
                if let Some((step, column)) = at(p) {
                    // Ctrl/Cmd+Alt: a flam, as the original's 909 pattern view
                    let flam = ui.input(|i| i.modifiers.command && i.modifiers.alt);
                    acts.push(BigAct::CellDown { column, step, flam });
                }
            } else if down && self.big_editor.was_down {
                let s = ((p.x - grid_x) / col_w).floor().clamp(0.0, 15.0) as usize;
                acts.push(BigAct::CellMove { step: s });
            }
        }
        if !down && self.big_editor.was_down {
            acts.push(BigAct::Release);
        }
        self.big_editor.was_down = down;
        let info = crate::row_menu::MenuInfo::of(self, m.row());
        let mut menu = None;
        let target = |p: Pos2| at(p).map(|(step, column)| Target::Drum { column, step });
        crate::row_menu::attach(ui, resp.id, rect, target, &info, &mut menu);
        if let Some(c) = menu {
            acts.push(BigAct::Menu(c));
        }
    }
}

/// A header command, the same for both kinds of editor.
enum Head {
    Length(u8),
    Shuffle,
    Shift(bool),
    Clear,
}

/// The step columns' lines, the playing step and the dimmed steps past the length.
fn paint_steps(
    painter: &egui::Painter,
    rect: Rect,
    col_w: f32,
    len: usize,
    playing: Option<usize>,
) {
    for s in 0..STEPS {
        let x = rect.left() + s as f32 * col_w;
        let col = Rect::from_min_max(pos2(x, rect.top()), pos2(x + col_w, rect.bottom()));
        if s >= len {
            painter.rect_filled(col, 0.0, Color32::from_black_alpha(110));
        }
        if playing == Some(s) {
            painter.rect_filled(col, 0.0, Color32::from_white_alpha(28));
        }
        let w = if s % 4 == 0 { 1.5 } else { 0.5 };
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(w, SLATE_LINE),
        );
    }
}

fn fade(c: Color32, past: bool) -> Color32 {
    if past { c.gamma_multiply(0.35) } else { c }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rests() -> Vec<u8> {
        let mut b = vec![0, 16];
        for _ in 0..16 {
            b.extend([0, 0, 0, 0, 0, 1]);
        }
        b
    }

    #[test]
    fn the_roll_covers_the_303s_three_octaves() {
        assert_eq!(PITCH_ROWS, 37);
        assert_eq!(pitch_name(LOW), "C1");
        assert_eq!(pitch_name(0), "C2");
        assert_eq!(pitch_name(13), "C#3");
        assert_eq!(pitch_name(HIGH), "C4");
    }

    #[test]
    fn a_pitch_is_the_note_byte_with_up_or_down() {
        let b = rests();
        for semi in LOW..=HIGH {
            let p = with_semi(&b, 3, semi);
            assert_eq!(semi_of(&p, 3), Some(semi), "{semi}");
            let st = &p[2 + 18..2 + 24];
            assert!(st[0] <= 12);
            assert!(!(st[3] == 1 && st[4] == 1));
            assert_eq!(st[5], 0);
        }
        assert_eq!(&with_semi(&b, 0, 19)[2..8], &[7, 0, 0, 1, 0, 0]);
        assert_eq!(&with_semi(&b, 0, -5)[2..8], &[7, 0, 0, 0, 1, 0]);
        assert_eq!(&with_semi(&b, 0, 12)[2..8], &[12, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_note_keeps_its_accent_and_slide_and_a_rest_clears_them() {
        let mut b = with_semi(&rests(), 2, 5);
        b[2 + 12 + 1] = 1;
        b[2 + 12 + 2] = 1;
        let c = with_semi(&b, 2, 17);
        assert_eq!(&c[2 + 12..2 + 18], &[5, 1, 1, 1, 0, 0]);
        let d = with_rest(&c, 2);
        assert_eq!(semi_of(&d, 2), None);
        assert_eq!(&d[2 + 13..2 + 18], &[0, 0, 0, 0, 1]);
    }
}
