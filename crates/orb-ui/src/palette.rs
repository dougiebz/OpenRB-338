//! The colors the windows share (task-128): the ink of the texts, the panel's background, the
//! slate of the boxes and the amber of the lamps. A color that one window alone uses stays in
//! that window's module.

use egui::Color32;

/// The text ink: the main texts of the windows.
pub const INK: Color32 = Color32::from_rgb(0xe9, 0xed, 0xf2);
/// The dimmed ink: the labels and the secondary texts.
pub const INK_DIM: Color32 = Color32::from_rgb(0x9a, 0xa7, 0xb8);
/// The background of the windows' boxes (the file browser); the panel's letterbox color until
/// task-179 put the desk of `backdrop` around the panel.
pub const BG: Color32 = Color32::from_rgb(0x1d, 0x21, 0x27);
/// The dark slate of the boxes' fills.
pub const SLATE_DARK: Color32 = Color32::from_rgb(0x2c, 0x35, 0x42);
/// The light slate of the boxes' outlines and the selection.
pub const SLATE_LINE: Color32 = Color32::from_rgb(0x56, 0x64, 0x7a);
/// The amber of the panel's lamps: the accent of the windows (a title, a warning).
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb0, 0x00);

/// This fork's control lanes (a 303's Up, Down, Accent and Slide rows, a drum machine's AC
/// row), set apart from the note lanes' slate: a violet tint, its two row shades, the ink of
/// their labels and the bar at their left edge and on the line above them.
pub const CONTROL_ROW: Color32 = Color32::from_rgb(0x3b, 0x2b, 0x58);
pub const CONTROL_ROW_ALT: Color32 = Color32::from_rgb(0x2f, 0x22, 0x47);
pub const CONTROL_INK: Color32 = Color32::from_rgb(0xcd, 0xb6, 0xff);
pub const CONTROL_EDGE: Color32 = Color32::from_rgb(0x95, 0x70, 0xe8);
/// The same for the ReBorn grids' darker rows.
pub const CONTROL_ROW_DIM: Color32 = Color32::from_rgb(0x22, 0x1a, 0x30);
pub const CONTROL_ROW_DIM_ALT: Color32 = Color32::from_rgb(0x1a, 0x14, 0x26);
/// The control lanes' cells: Up, Down, Accent, Slide (an AC hit is the accent's red).
pub const UP_CELL: Color32 = Color32::from_rgb(0x4f, 0xd8, 0xff);
pub const DOWN_CELL: Color32 = Color32::from_rgb(0x5a, 0x8c, 0xff);
pub const ACCENT_CELL: Color32 = Color32::from_rgb(0xff, 0x4a, 0x36);
pub const SLIDE_CELL: Color32 = Color32::from_rgb(0xff, 0x9a, 0x30);
