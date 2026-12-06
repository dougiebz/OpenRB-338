//! This fork's ReBorn grid editors (not upstream's; `docs/ui_spec.md` section 29): in the ReBorn
//! look ([`crate::skin::reborn`]) a grid editor of each row's current pattern sits in the
//! inserted column beside the row, on the row's display ([`crate::skin::reborn::screen`]).
//!
//! - The 303 rows: 13 pitches of the piano roll (an octave, C to C) over the 16 steps, then the Up,
//!   Down, Accent and Slide rows; a step without a note is a rest. The header shows the row, the
//!   pattern (A1..D8), this fork's key, the shuffle, this fork's octave arrows and the length with
//!   its two arrows. The octave arrows move the roll over the 303's three octaves (C1..C2, C2..C3,
//!   C3..C4: the note with Down, plain, with Up); the roll shows the notes at their real pitch, a
//!   click puts a note there (setting Up or Down as needed), and a step whose note is above or
//!   below the octave shown gets a mark at the roll's top or bottom edge.
//! - The 808 and 909 rows: the 11 instruments over the 16 steps (named as the panel names them),
//!   then the AC row. The 909's header has the entry switch of its pattern editor (Cycle, Low,
//!   High, Flam): flam is a value of a 909 cell, as in the song (`crate::drum_editor`).
//! - The step the row plays is lit while the song plays; the steps past the length are dimmed.
//!
//! The grids edit through the pattern editors' own commands ([`App::editor_act`] for a 303,
//! [`App::drum_editor_act`] for a drum machine) on the editors' state, which follows the row's
//! selected pattern: every change is one whole-pattern write through `App::write_pattern`, so
//! it is heard, marks the song modified, shows on the panel and in an open editor window, is
//! undone by Edit > Undo and is in the plugin's state. A drag is one change, as in the windows.

use egui::{Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::app::{App, View};
use crate::drum_editor::{AC, DRUMS, DrumAct, Entry, Machine, cell};
use crate::editor_frame::STEPS;
use crate::pattern_editor::{self as pe, Act, Flag, PITCHES};
use crate::row_menu::{self, MenuInfo, RowCmd, Target};
use crate::skin::reborn::{ORANGE, PRINT, RED, screen};

/// The inset of a grid editor in its display, in panel pixels.
pub const PAD: f32 = 3.0;
/// The header's height, in panel pixels.
pub const HEAD_H: f32 = 11.0;
/// The label column left of the steps, in panel pixels.
pub const KEY_W: f32 = 22.0;
/// The space between the piano roll and the flag rows, and between the drums and AC.
pub const SPLIT_H: f32 = 2.0;
/// The header's text size, in panel pixels.
pub const HEAD_TEXT: f32 = 7.0;

/// The rows of the grids: the empty cell of a light and of a dark row, the lines.
const ROW_LIGHT: Color32 = Color32::from_rgb(0x17, 0x1c, 0x20);
const ROW_DARK: Color32 = Color32::from_rgb(0x0f, 0x12, 0x15);
const LINE: Color32 = Color32::from_rgb(0x2c, 0x33, 0x3a);
const LINE_BAR: Color32 = Color32::from_rgb(0x4a, 0x52, 0x5c);
/// The piano roll's keys.
const KEY_WHITE: Color32 = Color32::from_rgb(0xc9, 0xcc, 0xcf);
const KEY_BLACK: Color32 = Color32::from_rgb(0x22, 0x25, 0x28);

/// A place on a grid editor (the tests click them; [`App::reborn_spot`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// A 303's piano roll cell.
    Note {
        step: usize,
        pitch: u8,
    },
    /// A 303's flag row cell.
    Flag {
        flag: Flag,
        step: usize,
    },
    /// A drum machine's cell: `column` 0 is the AC row, 1..=11 the instruments.
    Drum {
        column: usize,
        step: usize,
    },
    /// The length's arrows.
    LengthDown,
    LengthUp,
    /// This fork's octave arrows of a 303's roll.
    OctaveDown,
    OctaveUp,
    /// This fork's transpose arrows of a 303's pattern (a semitone down or up).
    TransposeDown,
    TransposeUp,
    /// The 909's entry switch.
    Entry(Entry),
    /// This fork's lane generator buttons in the header: GEN (a pattern in the Generate menu's
    /// style), < and > (the row's generator history), LIB (a library pattern matching the key
    /// and tempo), SND (the sound of that library pattern's song).
    Lane(LaneButton),
}

/// A lane generator button of a row's header ([`Spot::Lane`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneButton {
    Generate,
    Back,
    Forward,
    Library,
    Sound,
}

impl LaneButton {
    pub const ALL: [LaneButton; 5] = [
        LaneButton::Generate,
        LaneButton::Back,
        LaneButton::Forward,
        LaneButton::Library,
        LaneButton::Sound,
    ];

    fn label(self) -> &'static str {
        match self {
            LaneButton::Generate => "GEN",
            LaneButton::Back => "<",
            LaneButton::Forward => ">",
            LaneButton::Library => "LIB",
            LaneButton::Sound => "SND",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            LaneButton::Generate => "Generate a pattern for this row in the Generate menu's style",
            LaneButton::Back => "This row's previous generated pattern",
            LaneButton::Forward => "This row's next generated pattern",
            LaneButton::Library => {
                "A library pattern for this row from songs near this tempo (a 303's in the \
                 other 303's key)"
            }
            LaneButton::Sound => {
                "This row's sound as it was in the song its library pattern came from"
            }
        }
    }

    /// The row command the button runs ([`App::row_cmd`]).
    pub fn cmd(self) -> RowCmd {
        match self {
            LaneButton::Generate => RowCmd::GeneratePattern,
            LaneButton::Back => RowCmd::GenStep(false),
            LaneButton::Forward => RowCmd::GenStep(true),
            LaneButton::Library => RowCmd::Library(crate::library::LibCmd::MatchingPattern),
            LaneButton::Sound => RowCmd::Library(crate::library::LibCmd::PatternSound),
        }
    }
}

/// The grid editors' state between frames, kept by the app.
#[derive(Clone, Debug, Default)]
pub struct Grids {
    rows: [RowGrid; 4],
    /// Where the drawer handle drew last ([`App::drawer_handle`]).
    handle: Option<Rect>,
}

/// The drawer handle's size in panel pixels: a tab on the seam beside the 909's row.
pub const HANDLE_W: f32 = 9.0;
pub const HANDLE_H: f32 = 34.0;

/// The drawer handle in panel pixels: centered on the seam between the instrument rows and the
/// mixer strips, beside the 909's row. Closed, that seam is the cut ([`SPLIT`]); open, the
/// drawer's right edge (`SPLIT + GAP`), so the handle moves with the drawer.
pub fn handle_rect(open: bool) -> Rect {
    use crate::skin::reborn::{GAP, ROW_H, ROW_TOP, SPLIT};
    let x = if open { SPLIT + GAP } else { SPLIT };
    let y = ROW_TOP + ROW_H * 3.0 + ROW_H / 2.0;
    Rect::from_center_size(pos2(x, y), vec2(HANDLE_W, HANDLE_H))
}

/// One row's grid: where it drew last, the presses of the last frame and what it showed.
#[derive(Clone, Debug, Default)]
struct RowGrid {
    /// The piano roll (303) or the instruments (drums).
    upper: Option<Rect>,
    /// The flag rows (303) or the AC row (drums).
    lower: Option<Rect>,
    buttons: Vec<(Spot, Rect)>,
    upper_down: bool,
    lower_down: bool,
    /// The pattern and the playing step the grid showed.
    pattern: Option<u8>,
    playing: Option<usize>,
    /// This fork's: the octave a 303's roll shows (-1, 0, 1: from C1, C2, C3), and a note drag
    /// (Some(true) erases, Some(false) puts notes).
    octave: i32,
    paint: Option<bool>,
}

/// What a grid asks for.
enum Ask {
    Synth(Act),
    Drum(DrumAct),
    /// This fork's: the roll at a real pitch (`semi` from the 303's C, -12..=24).
    NoteDown {
        step: usize,
        semi: i32,
    },
    NoteMove {
        step: usize,
        semi: i32,
    },
    NoteRelease,
    /// This fork's lane generator buttons: a row command on the row's pattern.
    Cmd(RowCmd),
}

/// The mouse on a grid in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    Down(usize, usize),
    Held(Option<(usize, usize)>, Option<usize>),
    Release,
}

/// The cell `(step, row)` of a grid at `rect` of `rows` rows under `p`.
fn cell_at(rect: Rect, rows: usize, p: Pos2) -> Option<(usize, usize)> {
    if !rect.contains(p) {
        return None;
    }
    let s = ((p.x - rect.left()) / (rect.width() / STEPS as f32)).floor() as usize;
    let r = ((p.y - rect.top()) / (rect.height() / rows as f32)).floor() as usize;
    (s < STEPS && r < rows).then_some((s, r))
}

/// The cell of step `s`, row `r` of a grid at `rect` of `rows` rows.
pub fn cell_rect(rect: Rect, rows: usize, s: usize, r: usize) -> Rect {
    let (w, h) = (rect.width() / STEPS as f32, rect.height() / rows as f32);
    Rect::from_min_size(
        pos2(rect.left() + s as f32 * w, rect.top() + r as f32 * h),
        vec2(w, h),
    )
}

/// The press on the grid at `rect` of `rows` rows, interacted with as `id`; `was_down` is its
/// press at the last frame, updated (the pattern editors' rule, `editor_frame::grid_press`).
fn press(ui: &Ui, id: egui::Id, rect: Rect, rows: usize, was_down: &mut bool) -> Option<Press> {
    let r = ui.interact(rect, id, Sense::click_and_drag());
    if let Some((s, row)) = r.hover_pos().and_then(|p| cell_at(rect, rows, p)) {
        ui.painter().rect_filled(
            cell_rect(rect, rows, s, row),
            0.0,
            Color32::from_white_alpha(22),
        );
    }
    // the primary button only: a right click opens the row's menu (`crate::row_menu`)
    let down = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
    let first = !*was_down;
    *was_down = down;
    if down {
        let p = ui.input(|i| {
            if first {
                i.pointer.press_origin().or(i.pointer.latest_pos())
            } else {
                i.pointer.latest_pos()
            }
        });
        let cell = p.and_then(|p| cell_at(rect, rows, p));
        if first {
            cell.map(|(s, row)| Press::Down(s, row))
        } else {
            let column = p
                .map(|p| ((p.x - rect.left()) / (rect.width() / STEPS as f32)).floor())
                .filter(|s| (0.0..STEPS as f32).contains(s))
                .map(|s| s as usize);
            Some(Press::Held(cell, column))
        }
    } else if !first {
        Some(Press::Release)
    } else {
        None
    }
}

/// The step lines (stronger every four steps), the steps past `len` dimmed and the playing
/// step's column lit, over the grid at `rect`.
fn paint_columns(ui: &Ui, rect: Rect, len: usize, playing: Option<usize>, s: f32) {
    let p = ui.painter();
    let cw = rect.width() / STEPS as f32;
    for st in 0..=STEPS {
        let x = rect.left() + st as f32 * cw;
        let color = if st % 4 == 0 { LINE_BAR } else { LINE };
        p.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new((0.5 * s).max(1.0), color),
        );
    }
    if len < STEPS {
        let dim = Rect::from_min_max(pos2(rect.left() + len as f32 * cw, rect.top()), rect.max);
        p.rect_filled(dim, 0.0, Color32::from_black_alpha(130));
    }
    if let Some(st) = playing {
        let col = Rect::from_min_size(
            pos2(rect.left() + st as f32 * cw, rect.top()),
            vec2(cw, rect.height()),
        );
        p.rect_filled(col, 0.0, Color32::from_white_alpha(34));
        p.rect_stroke(
            col,
            0.0,
            Stroke::new((0.6 * s).max(1.0), ORANGE.gamma_multiply(0.9)),
            egui::StrokeKind::Inside,
        );
    }
}

/// A lit cell in the cell `c`: a rounded block, a little inset.
fn paint_cell(ui: &Ui, c: Rect, color: Color32, s: f32) {
    let inset = vec2((1.2 * s).max(1.0), (0.9 * s).max(0.75));
    let r = c.shrink2(inset);
    ui.painter().rect_filled(r, CornerRadius::same(1), color);
    // a glint on the cell's top edge
    ui.painter().line_segment(
        [
            r.left_top() + vec2(0.5, 0.5),
            r.right_top() + vec2(-0.5, 0.5),
        ],
        Stroke::new((0.4 * s).max(0.5), Color32::from_white_alpha(70)),
    );
}

/// `c`, dimmed for a step past the length.
fn dim(c: Color32, past: bool) -> Color32 {
    if past { c.gamma_multiply(0.45) } else { c }
}

/// The pattern's name on the panel: A1 .. D8.
pub fn pattern_name(p: u8) -> String {
    format!("{}{}", (b'A' + (p / 8).min(3)) as char, p % 8 + 1)
}

/// The row's name.
fn row_name(r: usize) -> &'static str {
    ["303-1", "303-2", "808", "909"][r.min(3)]
}

/// A small text.
fn text(ui: &Ui, at: Pos2, align: egui::Align2, t: &str, size: f32, color: Color32) -> Rect {
    ui.painter()
        .text(at, align, t, FontId::proportional(size), color)
}

/// A small triangle button pointing left or right in `r`; whether it was clicked.
fn arrow(ui: &Ui, id: egui::Id, r: Rect, right: bool, enabled: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    let color = if !enabled {
        PRINT.gamma_multiply(0.3)
    } else if resp.hovered() {
        ORANGE
    } else {
        PRINT
    };
    let c = r.center();
    let (w, h) = (r.width() * 0.32, r.height() * 0.38);
    let pts = if right {
        vec![
            pos2(c.x - w, c.y - h),
            pos2(c.x + w, c.y),
            pos2(c.x - w, c.y + h),
        ]
    } else {
        vec![
            pos2(c.x + w, c.y - h),
            pos2(c.x - w, c.y),
            pos2(c.x + w, c.y + h),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    enabled && resp.clicked()
}

/// An up (or down) arrow button at `r`: true when clicked.
fn varrow(ui: &Ui, id: egui::Id, r: Rect, up: bool, enabled: bool) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    let color = if !enabled {
        PRINT.gamma_multiply(0.3)
    } else if resp.hovered() {
        ORANGE
    } else {
        PRINT
    };
    let c = r.center();
    let (w, h) = (r.width() * 0.38, r.height() * 0.3);
    let pts = if up {
        vec![
            pos2(c.x - w, c.y + h),
            pos2(c.x, c.y - h),
            pos2(c.x + w, c.y + h),
        ]
    } else {
        vec![
            pos2(c.x - w, c.y - h),
            pos2(c.x + w, c.y - h),
            pos2(c.x, c.y + h),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
    enabled && resp.clicked()
}

impl App {
    /// Draws the four grid editors in the ReBorn panel at `view` and, with `input`, runs what
    /// they are asked (nothing while the file browser, a prompt or the error box is open).
    /// This fork's drawer handle: a tab on the seam beside the 909's row with an arrow, right
    /// to open the ReBorn drawer, left to close it ([`App::toggle_reborn`]), on every look.
    pub(crate) fn drawer_handle(&mut self, ui: &mut Ui, view: &View, input: bool) {
        use crate::skin::reborn::{PLATE_TOP, RIM, RIM_LIGHT};
        let open = self.theme().is_reborn();
        let h = handle_rect(open);
        let rect = view.rect(h.left(), h.top(), h.width(), h.height());
        self.reborn.handle = Some(rect);
        let r = ui.interact(
            rect,
            egui::Id::unique("orb reborn drawer handle"),
            Sense::click(),
        );
        let hot = input && r.hovered();
        let p = ui.painter();
        let round = CornerRadius::same((2.0 * view.scale).min(255.0) as u8);
        p.rect_filled(rect.expand(0.8 * view.scale), round, RIM);
        p.rect_filled(rect, round, if hot { RIM_LIGHT } else { PLATE_TOP });
        // the arrow: right to open, left to close
        let c = rect.center();
        let (w, hh) = (rect.width() * 0.32, rect.width() * 0.45);
        let dir = if open { -1.0 } else { 1.0 };
        let tip = pos2(c.x + dir * w, c.y);
        let back = c.x - dir * w;
        p.add(egui::Shape::convex_polygon(
            vec![tip, pos2(back, c.y - hh), pos2(back, c.y + hh)],
            if hot { Color32::WHITE } else { ORANGE },
            Stroke::NONE,
        ));
        if !input {
            return;
        }
        let tip = if open {
            "Close the ReBorn pattern editors"
        } else {
            "Open the ReBorn pattern editors"
        };
        if r.on_hover_text(tip).clicked() {
            self.toggle_reborn();
        }
    }

    /// Where the drawer handle drew last, on the screen.
    pub fn drawer_handle_rect(&self) -> Option<Rect> {
        self.reborn.handle
    }

    pub(crate) fn reborn_ui(&mut self, ui: &mut Ui, view: &View, input: bool) {
        if self.link.is_none() {
            for g in &mut self.reborn.rows {
                *g = RowGrid::default();
            }
            return;
        }
        for r in 0..4 {
            self.reborn_row(ui, view, r, input);
        }
    }

    /// Where the grid of row `row` (0..=3) drew `spot` last.
    /// This fork's: the octave row `row`'s roll shows (-1, 0, 1).
    pub fn reborn_octave(&self, row: usize) -> i32 {
        self.reborn.rows.get(row).map_or(0, |g| g.octave)
    }

    pub fn reborn_spot(&self, row: usize, spot: Spot) -> Option<Rect> {
        let g = self.reborn.rows.get(row)?;
        match spot {
            Spot::Note { step, pitch } => {
                let r = g.upper.filter(|_| row < 2)?;
                Some(cell_rect(
                    r,
                    PITCHES as usize,
                    step,
                    (PITCHES - 1 - pitch.min(PITCHES - 1)) as usize,
                ))
            }
            Spot::Flag { flag, step } => {
                let r = g.lower.filter(|_| row < 2)?;
                let i = Flag::ALL.iter().position(|&f| f == flag)?;
                Some(cell_rect(r, Flag::ALL.len(), step, i))
            }
            Spot::Drum { column, step } if row >= 2 => {
                if column == AC {
                    Some(cell_rect(g.lower?, 1, step, 0))
                } else {
                    Some(cell_rect(g.upper?, DRUMS, step, column - 1))
                }
            }
            Spot::Drum { .. } => None,
            other => g.buttons.iter().find(|(s, _)| *s == other).map(|&(_, r)| r),
        }
    }

    /// The pattern and the playing step the grid of row `row` showed last.
    pub fn reborn_shown(&self, row: usize) -> (Option<u8>, Option<usize>) {
        self.reborn
            .rows
            .get(row)
            .map_or((None, None), |g| (g.pattern, g.playing))
    }

    fn reborn_row(&mut self, ui: &mut Ui, view: &View, r: usize, input: bool) {
        let machine = Machine::of_row(r);
        // the editors' state follows the row's selected pattern: the grid edits that pattern
        match machine {
            Some(m) => self.drum_follow(m),
            None => self.editor_follow(r),
        }
        let pattern = self.panel.rows[r].pattern;
        let info = MenuInfo::of(self, r);
        // this fork's key display: both 303s' Tune and the keys they play
        let tune = [self.tune_of(0), self.tune_of(1)];
        let keys_heard = [self.heard_key(0), self.heard_key(1)];
        let Some(link) = &self.link else {
            return;
        };
        let bytes = link.pattern(r, pattern).to_vec();
        let playing = match r {
            0 | 1 => self.panel.playing_step303[r],
            2 => self.panel.playing_step808,
            _ => self.panel.playing_step909,
        };
        let labels = machine.map(|m| m.labels(&self.panel));
        let entry = machine
            .filter(|m| m.has_entry())
            .map(|m| self.drum_editor(m).entry);
        let s = view.scale;
        let sc = screen(r);
        let inner = view
            .rect(sc.left(), sc.top(), sc.width(), sc.height())
            .shrink(PAD * s);
        let len = pe::length(&bytes);
        let mut asks = Vec::new();
        let g = &mut self.reborn.rows[r];
        g.buttons.clear();
        g.pattern = Some(pattern);
        g.playing = playing;
        let id = |what: &str| egui::Id::unique(("orb reborn grid", r, what.to_string()));

        // ---- the header: the row, the pattern, the shuffle, (the 909's entry), the length ----
        let head = Rect::from_min_size(inner.min, vec2(inner.width(), HEAD_H * s));
        let cy = head.center().y;
        let t = HEAD_TEXT * s;
        let name = text(
            ui,
            pos2(head.left() + 1.0 * s, cy),
            egui::Align2::LEFT_CENTER,
            row_name(r),
            t * 1.15,
            ORANGE,
        );
        let pat = text(
            ui,
            pos2(name.right() + 6.0 * s, cy),
            egui::Align2::LEFT_CENTER,
            &pattern_name(pattern),
            t,
            PRINT,
        );
        let mut after = pat.right();
        // this fork's: the key the 303 plays (its pattern's key moved by its Tune)
        if r < 2
            && let Some(k) = crate::musickey::pattern_key(&bytes)
        {
            let k = k.moved(crate::musickey::tune_semis(tune[r]));
            let other = keys_heard[1 - r];
            let color = if other.is_some_and(|o| o != k) {
                RED
            } else {
                PRINT
            };
            let lab = text(
                ui,
                pos2(after + 6.0 * s, cy),
                egui::Align2::LEFT_CENTER,
                "KEY",
                t * 0.8,
                ORANGE,
            );
            after = text(
                ui,
                pos2(lab.right() + 3.0 * s, cy),
                egui::Align2::LEFT_CENTER,
                &k.short(),
                t,
                color,
            )
            .right();
        }
        if bytes[0] != 0 {
            after = text(
                ui,
                pos2(after + 6.0 * s, cy),
                egui::Align2::LEFT_CENTER,
                "SHUFFLE",
                t * 0.8,
                RED,
            )
            .right();
        }
        // where the controls at the right start, for the lane buttons between
        let mut limit = head.right();
        // the length at the right: "LEN" < n >
        let aw = 9.0 * s;
        let up = Rect::from_center_size(pos2(head.right() - aw / 2.0, cy), vec2(aw, HEAD_H * s));
        let val = Rect::from_center_size(pos2(up.left() - 7.0 * s, cy), vec2(14.0 * s, HEAD_H * s));
        let down = Rect::from_center_size(pos2(val.left() - aw / 2.0, cy), vec2(aw, HEAD_H * s));
        text(
            ui,
            val.center(),
            egui::Align2::CENTER_CENTER,
            &len.to_string(),
            t,
            ORANGE,
        );
        text(
            ui,
            pos2(down.left() - 2.0 * s, cy),
            egui::Align2::RIGHT_CENTER,
            "LEN",
            t * 0.8,
            PRINT,
        );
        g.buttons.push((Spot::LengthDown, down));
        g.buttons.push((Spot::LengthUp, up));
        limit = limit.min(down.left() - 18.0 * s);
        let mut new_len = None;
        if arrow(ui, id("len-"), down, false, input && len > 1) {
            new_len = Some(len - 1);
        }
        if arrow(ui, id("len+"), up, true, input && len < STEPS) {
            new_len = Some(len + 1);
        }
        if let Some(n) = new_len {
            asks.push(match machine {
                Some(_) => Ask::Drum(DrumAct::Length {
                    n: n as u8,
                    drag: false,
                }),
                None => Ask::Synth(Act::Length {
                    n: n as u8,
                    drag: false,
                }),
            });
        }
        // this fork's octave arrows of a 303's roll, left of the length: [v] C2 [^]
        if machine.is_none() {
            let oct = g.octave;
            let ow = 8.0 * s;
            let ou = Rect::from_center_size(
                pos2(down.left() - 18.0 * s - ow / 2.0, cy),
                vec2(ow, HEAD_H * s),
            );
            let ol =
                Rect::from_center_size(pos2(ou.left() - 9.0 * s, cy), vec2(18.0 * s, HEAD_H * s));
            let od = Rect::from_center_size(pos2(ol.left() - ow / 2.0, cy), vec2(ow, HEAD_H * s));
            text(
                ui,
                ol.center(),
                egui::Align2::CENTER_CENTER,
                &crate::big_editor::pitch_name(12 * oct),
                t,
                ORANGE,
            );
            text(
                ui,
                pos2(od.left() - 2.0 * s, cy),
                egui::Align2::RIGHT_CENTER,
                "OCT",
                t * 0.8,
                PRINT,
            );
            g.buttons.push((Spot::OctaveDown, od));
            g.buttons.push((Spot::OctaveUp, ou));
            if varrow(ui, id("oct-"), od, false, input && oct > -1) {
                g.octave = oct - 1;
            }
            if varrow(ui, id("oct+"), ou, true, input && oct < 1) {
                g.octave = oct + 1;
            }
            // this fork's transpose arrows, left of OCT: TRN [v] [^] (a semitone each, the
            // notes carry into the next octave: pattern_editor::transposed)
            let tu = Rect::from_center_size(
                pos2(od.left() - 26.0 * s - ow / 2.0, cy),
                vec2(ow, HEAD_H * s),
            );
            let td = Rect::from_center_size(pos2(tu.left() - ow / 2.0, cy), vec2(ow, HEAD_H * s));
            text(
                ui,
                pos2(td.left() - 2.0 * s, cy),
                egui::Align2::RIGHT_CENTER,
                "TRN",
                t * 0.8,
                PRINT,
            );
            g.buttons.push((Spot::TransposeDown, td));
            g.buttons.push((Spot::TransposeUp, tu));
            limit = limit.min(td.left() - 18.0 * s);
            if varrow(ui, id("trn-"), td, false, input) {
                asks.push(Ask::Synth(Act::Transpose { up: false }));
            }
            if varrow(ui, id("trn+"), tu, true, input) {
                asks.push(Ask::Synth(Act::Transpose { up: true }));
            }
        }
        // the 909's entry switch, left of the length
        if let Some(now) = entry {
            let mut x = down.left() - 24.0 * s;
            for e in Entry::ALL.into_iter().rev() {
                let (label, color) = match e {
                    Entry::Cycle => ("CYC", PRINT),
                    Entry::Low => ("LOW", crate::drum_editor::LOW),
                    Entry::High => ("HI", crate::drum_editor::HIGH),
                    Entry::Flam => ("FLAM", crate::drum_editor::FLAM),
                };
                let w = 17.0 * s;
                let b = Rect::from_min_size(
                    pos2(x - w, head.top() + 1.0 * s),
                    vec2(w, head.height() - 2.0 * s),
                );
                x -= w + 2.0 * s;
                let on = e == now;
                let resp = ui.interact(b, id(label), Sense::click());
                let fill = if on {
                    color.gamma_multiply(0.85)
                } else if resp.hovered() {
                    Color32::from_white_alpha(30)
                } else {
                    Color32::from_white_alpha(10)
                };
                ui.painter().rect_filled(b, CornerRadius::same(2), fill);
                let ink = if on { Color32::BLACK } else { color };
                text(
                    ui,
                    b.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    t * 0.75,
                    ink,
                );
                g.buttons.push((Spot::Entry(e), b));
                if input && resp.clicked() {
                    asks.push(Ask::Drum(DrumAct::Entry(e)));
                }
                limit = limit.min(b.left() - 4.0 * s);
            }
        }
        // this fork's lane generator buttons, after the key (and the shuffle), as many as fit
        {
            let mut x = after + 8.0 * s;
            for lb in LaneButton::ALL {
                let w = if lb.label().len() == 1 { 9.0 } else { 16.0 } * s;
                if x + w > limit {
                    break;
                }
                let b = Rect::from_min_size(
                    pos2(x, head.top() + 1.0 * s),
                    vec2(w, head.height() - 2.0 * s),
                );
                x += w + 2.0 * s;
                let on = match lb {
                    LaneButton::Back => info.history.is_some_and(|(n, _)| n > 1),
                    LaneButton::Forward => info.history.is_some_and(|(n, of)| n < of),
                    _ => true,
                };
                let resp = ui.interact(b, id(lb.label()), Sense::click());
                let fill = if on && input && resp.hovered() {
                    Color32::from_white_alpha(34)
                } else {
                    Color32::from_white_alpha(12)
                };
                ui.painter().rect_filled(b, CornerRadius::same(2), fill);
                let ink = match lb {
                    _ if !on => PRINT.gamma_multiply(0.35),
                    LaneButton::Generate | LaneButton::Library => ORANGE,
                    _ => PRINT,
                };
                text(
                    ui,
                    b.center(),
                    egui::Align2::CENTER_CENTER,
                    lb.label(),
                    t * 0.75,
                    ink,
                );
                g.buttons.push((Spot::Lane(lb), b));
                if input && on && resp.on_hover_text(lb.tip()).clicked() {
                    asks.push(Ask::Cmd(lb.cmd()));
                }
            }
        }

        // ---- the grids ----
        let top = head.bottom() + 1.0 * s;
        let left = inner.left() + KEY_W * s;
        let width = inner.right() - left;
        let split = SPLIT_H * s;
        match machine {
            None => {
                let n = PITCHES as usize + Flag::ALL.len();
                let rh = (inner.bottom() - top - split) / n as f32;
                let notes = Rect::from_min_size(pos2(left, top), vec2(width, rh * PITCHES as f32));
                let flags = Rect::from_min_size(
                    pos2(left, notes.bottom() + split),
                    vec2(width, rh * Flag::ALL.len() as f32),
                );
                g.upper = Some(notes);
                g.lower = Some(flags);
                // the keys and the rows
                for row in 0..PITCHES as usize {
                    let pitch = PITCHES - 1 - row as u8;
                    let black = pe::is_black(pitch);
                    let y = notes.top() + row as f32 * rh;
                    let band = Rect::from_min_size(pos2(left, y), vec2(width, rh));
                    ui.painter()
                        .rect_filled(band, 0.0, if black { ROW_DARK } else { ROW_LIGHT });
                    let kw = if black { KEY_W * 0.62 } else { KEY_W - 3.0 };
                    let key =
                        Rect::from_min_size(pos2(inner.left() + 1.0 * s, y), vec2(kw * s, rh))
                            .shrink2(vec2(0.0, (0.3 * s).min(rh * 0.1)));
                    ui.painter().rect_filled(
                        key,
                        CornerRadius::same(1),
                        if black { KEY_BLACK } else { KEY_WHITE },
                    );
                    if pitch.is_multiple_of(12) {
                        text(
                            ui,
                            pos2(key.right() - 1.5 * s, key.center().y),
                            egui::Align2::RIGHT_CENTER,
                            "C",
                            rh * 0.95,
                            Color32::from_rgb(0x30, 0x33, 0x36),
                        );
                    }
                }
                for (i, f) in Flag::ALL.into_iter().enumerate() {
                    let y = flags.top() + i as f32 * rh;
                    let band = Rect::from_min_size(pos2(left, y), vec2(width, rh));
                    // this fork: the control lanes in violet, apart from the note lanes
                    ui.painter().rect_filled(
                        band,
                        0.0,
                        if i % 2 == 0 {
                            crate::palette::CONTROL_ROW_DIM
                        } else {
                            crate::palette::CONTROL_ROW_DIM_ALT
                        },
                    );
                    let edge = Rect::from_min_size(band.min, vec2(1.5 * s, rh));
                    ui.painter()
                        .rect_filled(edge, 0.0, crate::palette::CONTROL_EDGE);
                    let label = match f {
                        Flag::Up => "UP",
                        Flag::Down => "DOWN",
                        Flag::Accent => "ACC",
                        Flag::Slide => "SLIDE",
                    };
                    text(
                        ui,
                        pos2(left - 2.0 * s, band.center().y),
                        egui::Align2::RIGHT_CENTER,
                        label,
                        (rh * 0.95).min(5.5 * s),
                        if f == Flag::Accent { RED } else { PRINT },
                    );
                }
                paint_columns(ui, notes, len, playing, s);
                paint_columns(ui, flags, len, playing, s);
                let base = 12 * g.octave;
                for st in 0..STEPS {
                    let past = st >= len;
                    if let Some(semi) = crate::big_editor::semi_of(&bytes, st) {
                        let accent = pe::flag(&bytes, st, Flag::Accent);
                        let color = dim(if accent { RED } else { ORANGE }, past);
                        let n = semi - base;
                        if (0..PITCHES as i32).contains(&n) {
                            let c = cell_rect(
                                notes,
                                PITCHES as usize,
                                st,
                                (PITCHES as i32 - 1 - n) as usize,
                            );
                            paint_cell(ui, c, color, s);
                        } else {
                            // above or below the octave shown: a mark at the edge
                            let col = cell_rect(notes, PITCHES as usize, st, 0);
                            let y = if n < 0 {
                                notes.bottom() - 1.2 * s
                            } else {
                                notes.top()
                            };
                            let m = Rect::from_min_size(
                                pos2(col.left() + col.width() * 0.2, y),
                                vec2(col.width() * 0.6, 1.2 * s),
                            );
                            ui.painter().rect_filled(m, 0.0, color.gamma_multiply(0.8));
                        }
                    }
                    for (i, f) in Flag::ALL.into_iter().enumerate() {
                        if pe::flag(&bytes, st, f) {
                            let color = match f {
                                Flag::Accent => RED,
                                Flag::Slide => ORANGE,
                                _ => PRINT,
                            };
                            let c = cell_rect(flags, Flag::ALL.len(), st, i);
                            paint_cell(ui, c, dim(color, past), s);
                        }
                    }
                }
                if input {
                    let rows = PITCHES as usize;
                    let oct_now = g.octave;
                    let semi = |row: usize| 12 * oct_now + (PITCHES as usize - 1 - row) as i32;
                    match press(ui, id("notes"), notes, rows, &mut g.upper_down) {
                        Some(Press::Down(step, row)) => asks.push(Ask::NoteDown {
                            step,
                            semi: semi(row),
                        }),
                        Some(Press::Held(Some((step, row)), _)) => asks.push(Ask::NoteMove {
                            step,
                            semi: semi(row),
                        }),
                        Some(Press::Release) => asks.push(Ask::NoteRelease),
                        _ => {}
                    }
                    let rows = Flag::ALL.len();
                    match press(ui, id("flags"), flags, rows, &mut g.lower_down) {
                        Some(Press::Down(step, row)) => asks.push(Ask::Synth(Act::FlagDown {
                            flag: Flag::ALL[row],
                            step,
                        })),
                        Some(Press::Held(_, Some(step))) => {
                            asks.push(Ask::Synth(Act::FlagMove { step }))
                        }
                        Some(Press::Release) => asks.push(Ask::Synth(Act::Release)),
                        _ => {}
                    }
                    // this fork's right-click menu (`crate::row_menu`)
                    let mut menu = None;
                    let pr = PITCHES as usize;
                    let t = |p| cell_at(notes, pr, p).map(|_| Target::Notes);
                    row_menu::attach(ui, id("notes"), notes, t, &info, &mut menu);
                    let t = |p| cell_at(flags, rows, p).map(|(_, r)| Target::Flag(Flag::ALL[r]));
                    row_menu::attach(ui, id("flags"), flags, t, &info, &mut menu);
                    if let Some(c) = menu {
                        asks.push(Ask::Synth(Act::Row(c)));
                    }
                } else {
                    g.upper_down = false;
                    g.lower_down = false;
                }
            }
            Some(m) => {
                let n = DRUMS + 1;
                let rh = (inner.bottom() - top - split) / n as f32;
                let drums = Rect::from_min_size(pos2(left, top), vec2(width, rh * DRUMS as f32));
                let ac = Rect::from_min_size(pos2(left, drums.bottom() + split), vec2(width, rh));
                g.upper = Some(drums);
                g.lower = Some(ac);
                let labels = labels.unwrap_or(["?"; DRUMS]);
                for (i, label) in labels.iter().enumerate() {
                    let y = drums.top() + i as f32 * rh;
                    let band = Rect::from_min_size(pos2(left, y), vec2(width, rh));
                    ui.painter().rect_filled(
                        band,
                        0.0,
                        if i % 2 == 0 { ROW_LIGHT } else { ROW_DARK },
                    );
                    text(
                        ui,
                        pos2(left - 2.0 * s, band.center().y),
                        egui::Align2::RIGHT_CENTER,
                        label,
                        (rh * 0.85).min(6.5 * s),
                        PRINT,
                    );
                }
                // this fork: the AC row is a control lane, in violet
                ui.painter()
                    .rect_filled(ac, 0.0, crate::palette::CONTROL_ROW_DIM);
                let edge = Rect::from_min_size(ac.min, vec2(1.5 * s, ac.height()));
                ui.painter()
                    .rect_filled(edge, 0.0, crate::palette::CONTROL_EDGE);
                text(
                    ui,
                    pos2(left - 2.0 * s, ac.center().y),
                    egui::Align2::RIGHT_CENTER,
                    "AC",
                    (rh * 0.85).min(6.5 * s),
                    RED,
                );
                paint_columns(ui, drums, len, playing, s);
                paint_columns(ui, ac, len, playing, s);
                for st in 0..STEPS {
                    let past = st >= len;
                    for col in 1..=DRUMS {
                        if let Some(color) = m.color(cell(&bytes, st, col)) {
                            let color = if m == Machine::Tr808 { ORANGE } else { color };
                            let c = cell_rect(drums, DRUMS, st, col - 1);
                            paint_cell(ui, c, dim(color, past), s);
                        }
                    }
                    if cell(&bytes, st, AC) != 0 {
                        paint_cell(ui, cell_rect(ac, 1, st, 0), dim(RED, past), s);
                    }
                }
                if input {
                    match press(ui, id("drums"), drums, DRUMS, &mut g.upper_down) {
                        Some(Press::Down(step, row)) => asks.push(Ask::Drum(DrumAct::CellDown {
                            column: row + 1,
                            step,
                        })),
                        Some(Press::Held(_, Some(step))) => {
                            asks.push(Ask::Drum(DrumAct::CellMove { step }))
                        }
                        Some(Press::Release) => asks.push(Ask::Drum(DrumAct::Release)),
                        _ => {}
                    }
                    match press(ui, id("ac"), ac, 1, &mut g.lower_down) {
                        Some(Press::Down(step, _)) => {
                            asks.push(Ask::Drum(DrumAct::CellDown { column: AC, step }))
                        }
                        Some(Press::Held(_, Some(step))) => {
                            asks.push(Ask::Drum(DrumAct::CellMove { step }))
                        }
                        Some(Press::Release) => asks.push(Ask::Drum(DrumAct::Release)),
                        _ => {}
                    }
                    // this fork's right-click menu (`crate::row_menu`)
                    let mut menu = None;
                    let t = |p| {
                        cell_at(drums, DRUMS, p).map(|(step, r)| Target::Drum {
                            column: r + 1,
                            step,
                        })
                    };
                    row_menu::attach(ui, id("drums"), drums, t, &info, &mut menu);
                    let t =
                        |p| cell_at(ac, 1, p).map(|(step, _)| Target::Drum { column: AC, step });
                    row_menu::attach(ui, id("ac"), ac, t, &info, &mut menu);
                    if let Some(c) = menu {
                        asks.push(Ask::Drum(DrumAct::Row(c)));
                    }
                } else {
                    g.upper_down = false;
                    g.lower_down = false;
                }
            }
        }
        for a in asks {
            match (a, machine) {
                (Ask::Synth(a), None) => self.editor_act(r, a),
                (Ask::Drum(a), Some(m)) => self.drum_editor_act(m, a),
                (Ask::NoteDown { step, semi }, None) => {
                    let Some(link) = &self.link else {
                        continue;
                    };
                    let b = link.pattern(r, self.panel.rows[r].pattern).to_vec();
                    let erase = crate::big_editor::semi_of(&b, step) == Some(semi);
                    self.reborn.rows[r].paint = Some(erase);
                    self.big_note(r, step, semi, erase, false);
                }
                (Ask::NoteMove { step, semi }, None) => {
                    if let Some(erase) = self.reborn.rows[r].paint {
                        self.big_note(r, step, semi, erase, true);
                    }
                }
                (Ask::NoteRelease, None) => self.reborn.rows[r].paint = None,
                (Ask::Cmd(c), _) => {
                    let p = self.panel.rows[r].pattern;
                    self.row_cmd(r, p, c);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pattern_names_are_the_panels() {
        assert_eq!(pattern_name(0), "A1");
        assert_eq!(pattern_name(7), "A8");
        assert_eq!(pattern_name(8), "B1");
        assert_eq!(pattern_name(31), "D8");
    }

    #[test]
    fn the_cells_tile_the_grid() {
        let r = Rect::from_min_size(pos2(10.0, 20.0), vec2(160.0, 26.0));
        for (s, row) in [(0, 0), (15, 12), (7, 6)] {
            let c = cell_rect(r, 13, s, row);
            assert_eq!(cell_at(r, 13, c.center()), Some((s, row)));
        }
        assert_eq!(cell_at(r, 13, pos2(9.0, 21.0)), None);
        assert_eq!(cell_at(r, 13, r.max), None);
    }
}
