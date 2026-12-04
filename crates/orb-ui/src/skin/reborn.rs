//! This fork's ReBorn look (not upstream's; `docs/ui_spec.md` section 27): the photo panel
//! ([`super::svg::photo`]) unchanged but wider. The panel is cut at [`SPLIT`], between the
//! instrument rows (the pattern strips, the 303s, the 808 and the 909) and the column of the
//! mixer strips and the effects; a column [`GAP`] units wide is inserted there, and in it, beside
//! each row, a grid editor of that row's current pattern (`crate::reborn`, which draws the grids
//! and runs their input).
//!
//! The layout is the photo skin's table with every row that starts at or right of the cut moved
//! right by [`GAP`] (the rows that straddle the cut, the transport's background and the rows'
//! focus areas, are widened by it); the controls keep their order, so the controller, the keys
//! and the model are the photo skin's. The skin draws the photo panel twice, clipped at the cut,
//! once in place and once moved right, and draws the inserted column's plate between the two.

use std::sync::{Arc, OnceLock};

use egui::{Color32, CornerRadius, FontId, Rect, Stroke, Ui, UiBuilder, Vec2, pos2, vec2};

use super::svg::SvgSkin;
use super::{Ctl, Frame, Layout, Skin};
use crate::app::View;
use crate::layout::{PANEL_H, PANEL_W};

/// Where the photo panel is cut, in panel pixels: the left edge of the mixer strips (`mixer1.bg`
/// .. `mixer4.bg`), the right edge of the instrument rows.
pub const SPLIT: f32 = 456.0;
/// The width of the inserted column, in panel pixels.
pub const GAP: f32 = 336.0;
/// The ReBorn panel's size, in panel pixels.
pub const SIZE: Vec2 = vec2(PANEL_W + GAP, PANEL_H);

/// The top of row `r`'s band (0..=3: 303-1, 303-2, 808, 909) and the band's height (the
/// `row` areas of the table).
pub const ROW_TOP: f32 = 50.0;
pub const ROW_H: f32 = 115.0;

/// The inset of a row's display (its grid editor's screen) in its band of the column.
pub const INSET_X: f32 = 5.0;
pub const INSET_Y: f32 = 3.0;

/// The plate of the inserted column, top and bottom of its gradient.
pub const PLATE_TOP: Color32 = Color32::from_rgb(0x26, 0x29, 0x2d);
pub const PLATE_BOTTOM: Color32 = Color32::from_rgb(0x1a, 0x1c, 0x1f);
/// A display's glass and its rim.
pub const SCREEN: Color32 = Color32::from_rgb(0x0b, 0x0d, 0x0e);
pub const RIM: Color32 = Color32::from_rgb(0x05, 0x06, 0x07);
pub const RIM_LIGHT: Color32 = Color32::from_rgb(0x3a, 0x3e, 0x44);
/// The accents: the panel's orange and red.
pub const ORANGE: Color32 = Color32::from_rgb(0xff, 0x7a, 0x1a);
pub const RED: Color32 = Color32::from_rgb(0xe8, 0x40, 0x2a);
/// The plate's printed text.
pub const PRINT: Color32 = Color32::from_rgb(0xc9, 0xcd, 0xd2);

/// The display of row `r` (0..=3) in panel pixels: where its grid editor is drawn.
pub fn screen(r: usize) -> Rect {
    Rect::from_min_size(
        pos2(SPLIT + INSET_X, ROW_TOP + ROW_H * r as f32 + INSET_Y),
        vec2(GAP - 2.0 * INSET_X, ROW_H - 2.0 * INSET_Y),
    )
}

/// The photo skin's table rows moved for the ReBorn panel: a row at or right of [`SPLIT`]
/// moves right by [`GAP`], a row that straddles it grows by [`GAP`], the panel row is
/// [`SIZE`].
pub fn widened(rows: &[Ctl]) -> Vec<Ctl> {
    rows.iter()
        .cloned()
        .map(|mut r| {
            if r.kind == "panel" {
                r.w = SIZE.x;
            } else if r.x >= SPLIT {
                r.x += GAP;
            } else if r.x + r.w > SPLIT {
                r.w += GAP;
            }
            r
        })
        .collect()
}

/// The ReBorn skin: the photo skin drawn in two pieces around the inserted column.
pub struct RebornSkin {
    inner: Arc<SvgSkin>,
    layout: Layout,
}

impl RebornSkin {
    /// The ReBorn panel around `inner` (a skin of the modern table).
    pub fn new(inner: Arc<SvgSkin>) -> Result<Self, String> {
        let rows = crate::skin::table::parse(crate::layout::LAYOUT_TSV)?;
        let layout = Layout::from_rows(&widened(&rows))?;
        Ok(Self { inner, layout })
    }

    /// The photo skin it draws.
    pub fn inner(&self) -> &Arc<SvgSkin> {
        &self.inner
    }
}

impl Skin for RebornSkin {
    fn layout(&self) -> &Layout {
        &self.layout
    }

    fn paint(&self, ui: &mut Ui, view: &View, f: &Frame) {
        let cut = view.origin.x + SPLIT * view.scale;
        let moved = View {
            origin: view.origin + vec2(GAP * view.scale, 0.0),
            scale: view.scale,
        };
        let clip = ui.clip_rect();
        // the left piece in place, the right piece moved: each the whole photo panel clipped
        let left = Rect::from_min_max(clip.min, pos2(cut.min(clip.max.x), clip.max.y));
        let right = Rect::from_min_max(pos2(cut + GAP * view.scale, clip.min.y), clip.max);
        for (v, c) in [(view, left), (&moved, right)] {
            if c.width() <= 0.0 {
                continue;
            }
            let mut piece = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
            piece.set_clip_rect(c);
            self.inner.paint(&mut piece, v, f);
        }
        paint_column(ui, view);
    }
}

/// The inserted column's plate: a dark brushed plate, the panel's seams at the rows' edges, a
/// display per row and the title in the transport's band.
fn paint_column(ui: &Ui, view: &View) {
    let p = ui.painter();
    let col = view.rect(SPLIT, 0.0, GAP, PANEL_H);
    let mut mesh = egui::Mesh::default();
    for (pt, c) in [
        (col.left_top(), PLATE_TOP),
        (col.right_top(), PLATE_TOP),
        (col.right_bottom(), PLATE_BOTTOM),
        (col.left_bottom(), PLATE_BOTTOM),
    ] {
        mesh.colored_vertex(pt, c);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    let s = view.scale;
    // fine horizontal brushing
    let mut y = 1.0;
    while y < PANEL_H {
        let a = if (y as i32) % 3 == 0 { 7 } else { 4 };
        let r = view.rect(SPLIT, y, GAP, 0.5);
        p.rect_filled(r, 0.0, Color32::from_white_alpha(a));
        y += 2.0;
    }
    // the seams: the cut's two sides and the rows' edges
    let seam = Stroke::new((1.2 * s).max(1.0), crate::backdrop::SEAM);
    for x in [SPLIT, SPLIT + GAP] {
        p.line_segment(
            [
                view.rect(x, 0.0, 0.0, 0.0).min,
                view.rect(x, PANEL_H, 0.0, 0.0).min,
            ],
            seam,
        );
    }
    for r in 0..4 {
        let y = ROW_TOP + ROW_H * r as f32;
        p.line_segment(
            [
                view.rect(SPLIT, y, 0.0, 0.0).min,
                view.rect(SPLIT + GAP, y, 0.0, 0.0).min,
            ],
            seam,
        );
    }
    // the title in the transport's band, a thin orange rule under it
    let title = view.rect(SPLIT, 0.0, GAP, ROW_TOP);
    p.text(
        pos2(title.left() + 14.0 * s, title.top() + 21.0 * s),
        egui::Align2::LEFT_CENTER,
        "ReBorn",
        FontId::proportional(19.0 * s),
        ORANGE,
    );
    p.text(
        pos2(title.left() + 15.0 * s, title.top() + 37.0 * s),
        egui::Align2::LEFT_CENTER,
        "PATTERN GRID EDITOR",
        FontId::proportional(6.5 * s),
        PRINT,
    );
    let rule = view.rect(SPLIT + 100.0, 36.5, GAP - 114.0, 1.0);
    p.rect_filled(rule, 0.0, ORANGE.gamma_multiply(0.8));
    let rule = view.rect(SPLIT + 100.0, 38.5, GAP - 114.0, 0.6);
    p.rect_filled(rule, 0.0, RED.gamma_multiply(0.6));
    // a display per row, sunk into the plate
    for r in 0..4 {
        let sc = screen(r);
        let rect = view.rect(sc.left(), sc.top(), sc.width(), sc.height());
        p.rect_filled(rect.expand(1.0 * s), CornerRadius::same(3), RIM);
        p.rect_filled(rect, CornerRadius::same(2), SCREEN);
        // the rim's lower edge catches the light
        p.line_segment(
            [
                rect.left_bottom() + vec2(2.0 * s, 1.2 * s),
                rect.right_bottom() + vec2(-2.0 * s, 1.2 * s),
            ],
            Stroke::new((0.6 * s).max(0.5), RIM_LIGHT),
        );
    }
}

/// The ReBorn drawer on the modern skin (the same table, so the same cut and rows).
pub fn reborn_modern() -> Arc<RebornSkin> {
    static SKIN: OnceLock<Arc<RebornSkin>> = OnceLock::new();
    SKIN.get_or_init(|| {
        Arc::new(RebornSkin::new(super::svg::modern()).expect("the ReBorn skin's layout"))
    })
    .clone()
}

/// The ReBorn skin over the photo skin.
pub fn reborn() -> Arc<RebornSkin> {
    static SKIN: OnceLock<Arc<RebornSkin>> = OnceLock::new();
    SKIN.get_or_init(|| {
        Arc::new(RebornSkin::new(super::svg::photo()).expect("the ReBorn skin's layout"))
    })
    .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ReBorn layout is the photo layout with the right column moved by the gap: the same
    /// controls in the same order, the left ones in place.
    #[test]
    fn the_layout_is_the_photo_layout_widened() {
        let photo = super::super::svg::photo();
        let reborn = reborn();
        let (p, r) = (photo.layout(), reborn.layout());
        assert_eq!(r.size, SIZE);
        assert_eq!(p.controls.len(), r.controls.len());
        for (a, b) in p.controls.iter().zip(&r.controls) {
            assert_eq!(a.id, b.id);
            let dx = if a.x >= SPLIT { GAP } else { 0.0 };
            assert_eq!((a.x + dx, a.y, a.w, a.h), (b.x, b.y, b.w, b.h), "{}", a.id);
        }
        // the mixer and the effects moved, the 909 did not
        let x = |l: &Layout, id: &str| l.control(id).unwrap().x;
        assert_eq!(x(r, "mixer1.level"), x(p, "mixer1.level") + GAP);
        assert_eq!(x(r, "pcf.pattern"), x(p, "pcf.pattern") + GAP);
        assert_eq!(x(r, "transport.play"), x(p, "transport.play"));
        // the rows' focus areas span the grids too
        assert_eq!(r.row_at(pos2(SPLIT + 10.0, 60.0)), Some(0));
        assert_eq!(r.row_at(pos2(SPLIT + GAP + 60.0, 400.0)), Some(3));
        // the logo moved with the right column
        assert!(r.on_logo(pos2(474.0 + GAP + 1.0, 2.0)));
        assert!(!r.on_logo(pos2(475.0, 2.0)));
        // nothing of the panel is left in the inserted column but the straddling backgrounds
        for c in &r.controls {
            assert!(
                c.x + c.w <= SPLIT || c.x >= SPLIT + GAP,
                "{} in the column",
                c.id
            );
        }
        // the four displays are in the column, one per row
        for k in 0..4 {
            let s = screen(k);
            assert!(s.left() >= SPLIT && s.right() <= SPLIT + GAP);
            assert_eq!(r.row_at(s.center()), Some(k));
        }
    }
}
