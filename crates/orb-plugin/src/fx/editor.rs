//! An effect plugin's editor (task-351): the effect's section of the panel, drawn by the modern
//! skin as in the instrument's editor and played with the panel's own control behavior
//! (`orb_ui::model::Panel`, `orb_ui::behavior`), under a menu bar whose Help menu has About.
//! The delay's Send, which ReBirth has on the mixer, is a slider under the section.
//!
//! A control's change sets its host parameter as one gesture, so the host records and saves it;
//! the panel shows the parameters' values in every frame.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Pos2, Rect, Sense, Vec2};
use nice_plug::context::gui::GuiContext;
use nice_plug::editor::dpi::{LogicalSize, Size};
use nice_plug_egui::baseview::HandlerError;
use nice_plug_egui::{
    EguiEditor, EguiEditorState, EguiNiceSettings, Frame, KeyCapture, NiceEguiApp, RepaintNotifier,
    create_egui_editor,
};
use orb_ui::app::View;
use orb_ui::behavior::{self, Fader};
use orb_ui::embed::Lit;
use orb_ui::model::{Event, Panel};
use orb_ui::skin::{Ctl, Frame as SkinFrame, Skin};

use super::{Effect, FxParams, What};
use crate::editor::{RepaintClock, guard};
use crate::instance::HostParam;

/// The section's scale in the window (points per panel pixel).
pub const SCALE: f32 = 3.0;
/// The menu bar's height and the Send strip's (the delay only), points.
pub const MENU_H: f32 = 24.0;
pub const SEND_H: f32 = 30.0;
/// The panel's margin around the section, points.
pub const MARGIN: f32 = 8.0;

/// The editor's size for `effect`, logical points.
pub fn size(effect: Effect) -> (u32, u32) {
    let r = section_rect(effect);
    let send = if effect == Effect::Delay { SEND_H } else { 0.0 };
    (
        (r.width() * SCALE + 2.0 * MARGIN).ceil() as u32,
        (r.height() * SCALE + 2.0 * MARGIN + MENU_H + send).ceil() as u32,
    )
}

/// The effect's section in the modern skin's units: its background row (`<section>.bg` in
/// `assets/ui/layout.tsv`).
pub fn section_rect(effect: Effect) -> Rect {
    let id = format!("{}.bg", effect.section());
    orb_ui::skin::table::parse(orb_ui::layout::LAYOUT_TSV)
        .ok()
        .and_then(|rows| rows.into_iter().find(|c| c.id == id))
        .map(|c| Rect::from_min_size(Pos2::new(c.x, c.y), Vec2::new(c.w, c.h)))
        .expect("the modern skin's layout has the effect's background")
}

/// The editor of an effect plugin.
pub fn create(params: Arc<FxParams>) -> Option<EguiEditor<FxApp>> {
    let (w, h) = size(params.effect());
    let state =
        EguiEditorState::from_size(Size::Logical(LogicalSize::new(w as f64, h as f64)), 1.0);
    let settings = EguiNiceSettings::new().with_tile(params.effect().name());
    let notifier = RepaintNotifier::new();
    let app = FxApp {
        params,
        notifier: notifier.clone(),
        clock: None,
        gui: None,
        panel: Panel::new(),
        about: false,
        drag: None,
        rects: Vec::new(),
        unsent: Vec::new(),
    };
    create_egui_editor(state, notifier, settings, app)
}

/// A knob or fader drag: the control, the position and the pointer's y at its start.
#[derive(Clone, Debug)]
struct Drag {
    id: String,
    p0: i32,
    y0: f32,
    fine: bool,
}

/// The egui app of one open editor.
pub struct FxApp {
    params: Arc<FxParams>,
    notifier: RepaintNotifier,
    clock: Option<RepaintClock>,
    gui: Option<GuiContext>,
    panel: Panel,
    about: bool,
    drag: Option<Drag>,
    /// The changes made without a host (the tests' app): (parameter index, value).
    unsent: Vec<(usize, i32)>,
    /// Where the section's controls were drawn in the last frame (points), by layout id.
    rects: Vec<(String, Rect)>,
}

/// The layout id of each of the effect's controllers (`orb_ui::link::controls`).
fn control_ids(effect: Effect) -> HashMap<u8, String> {
    let d = effect.device();
    orb_ui::link::controls()
        .into_iter()
        .filter(|(_, (dev, _))| *dev == d)
        .map(|(id, (_, c))| (c, id))
        .collect()
}

impl FxApp {
    /// An app without a host, for the tests: its changes are kept ([`FxApp::take_unsent`]).
    pub fn headless(params: Arc<FxParams>) -> Self {
        FxApp {
            params,
            notifier: RepaintNotifier::new(),
            clock: None,
            gui: None,
            panel: Panel::new(),
            about: false,
            drag: None,
            rects: Vec::new(),
            unsent: Vec::new(),
        }
    }

    /// The parameter changes made without a host since the last call.
    pub fn take_unsent(&mut self) -> Vec<(usize, i32)> {
        std::mem::take(&mut self.unsent)
    }

    /// One frame of the window's content in `ui` (the menu, the section, the Send, About).
    pub fn frame_ui(&mut self, ui: &mut egui::Ui) {
        self.adopt();
        let full = ui.max_rect();
        let menu = Rect::from_min_size(full.min, Vec2::new(full.width(), MENU_H));
        ui.scope_builder(egui::UiBuilder::new().max_rect(menu), |ui| self.menu(ui));
        let send = if self.params.effect() == Effect::Delay {
            SEND_H
        } else {
            0.0
        };
        let body = Rect::from_min_max(
            Pos2::new(full.min.x + MARGIN, full.min.y + MENU_H + MARGIN),
            Pos2::new(full.max.x - MARGIN, full.max.y - MARGIN - send),
        );
        self.section(ui, body);
        if send > 0.0 {
            let r = Rect::from_min_max(
                Pos2::new(full.min.x + MARGIN, full.max.y - send),
                Pos2::new(full.max.x - MARGIN, full.max.y),
            );
            self.send_slider(ui, r);
        }
        let ctx = ui.ctx().clone();
        self.about_window(&ctx);
    }

    /// Where control `id` was drawn in the last frame.
    pub fn control_rect(&self, id: &str) -> Option<Rect> {
        self.rects.iter().find(|(i, _)| i == id).map(|(_, r)| *r)
    }

    /// The panel's value of a knob, fader, switch or toggle (the engine's byte it shows).
    pub fn panel(&self) -> &Panel {
        &self.panel
    }

    /// Whether Help > About is open.
    pub fn about_is_open(&self) -> bool {
        self.about
    }

    /// Opens Help > About.
    pub fn show_about(&mut self) {
        self.about = true;
    }

    /// Sets parameter `i` to `v` through the host, as one gesture.
    fn set_param(&mut self, i: usize, v: i32) {
        let Some(gui) = &self.gui else {
            self.unsent.push((i, v));
            return;
        };
        let p = self.params.param_at(i);
        if p.value() == v {
            return;
        }
        let s = gui.param_setter();
        match p {
            HostParam::Stepped(p) => {
                s.begin_set_parameter(p);
                s.set_parameter(p, v);
                s.end_set_parameter(p);
            }
            HostParam::Continuous(p, _) => {
                s.begin_set_parameter(p);
                s.set_parameter(p, v as f32);
                s.end_set_parameter(p);
            }
        }
    }

    /// The panel's changes to the parameters.
    fn send_events(&mut self) {
        let effect = self.params.effect();
        let ids = control_ids(effect);
        for e in std::mem::take(&mut self.panel.events) {
            let Event::Set { id, value } = e else {
                continue;
            };
            let Some((&c, _)) = ids.iter().find(|(_, i)| **i == id) else {
                continue;
            };
            if let Some(i) = self
                .params
                .defs()
                .iter()
                .position(|d| d.what == What::Ctrl(c))
            {
                self.set_param(i, value);
            }
        }
    }

    /// The panel shows the parameters' values.
    fn adopt(&mut self) {
        let effect = self.params.effect();
        let ids = control_ids(effect);
        let values = self.params.values();
        for (d, v) in self.params.defs().iter().zip(values) {
            if let What::Ctrl(c) = d.what
                && let Some(id) = ids.get(&c)
            {
                self.panel.adopt(id, v);
            }
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let name = self.params.effect().name();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Help", |ui| {
                if ui.button(format!("About {name}")).clicked() {
                    self.about = true;
                    ui.close();
                }
            });
        });
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.about {
            return;
        }
        let name = self.params.effect().name();
        let mut open = true;
        egui::Window::new(format!("About {name}"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                    orb_ui::app::paint_part_in(
                        ui,
                        orb_ui::art::PartSet::embedded(),
                        orb_ui::about::ICON_PART,
                        rect,
                        None,
                        egui::Color32::WHITE,
                    );
                    ui.vertical(|ui| {
                        ui.heading(name);
                        ui.label(format!(
                            "ReBirth's {} as an effect plugin of {}",
                            effect_word(self.params.effect()),
                            orb_ui::about::NAME
                        ));
                        ui.label(format!("Version {}", orb_ui::about::VERSION));
                        ui.hyperlink(orb_ui::about::URL);
                    });
                });
            });
        if !open {
            self.about = false;
        }
    }

    /// The section: drawn, then its controls' input.
    fn section(&mut self, ui: &mut egui::Ui, area: Rect) {
        let skin = orb_ui::skin::svg::modern();
        let effect = self.params.effect();
        let sec = section_rect(effect);
        let scale = (area.width() / sec.width())
            .min(area.height() / sec.height())
            .max(0.01);
        let on_screen = sec.size() * scale;
        let min = area.center() - on_screen / 2.0;
        let view = View {
            origin: min - sec.min.to_vec2() * scale,
            scale,
        };
        let screen = Rect::from_min_size(min, on_screen);
        let layout = skin.layout();
        let controls: Vec<(usize, Ctl)> = layout
            .controls
            .iter()
            .enumerate()
            .filter(|(_, c)| c.section == effect.section())
            .map(|(n, c)| (n, c.clone()))
            .collect();
        // the input first, as the instrument's panel does
        let mut pressed = vec![false; layout.controls.len()];
        let now = ui.input(|i| i.time);
        self.rects.clear();
        for (n, c) in &controls {
            let r = Rect::from_min_size(
                view.origin + Vec2::new(c.x, c.y) * scale,
                Vec2::new(c.w, c.h) * scale,
            );
            self.rects.push((c.id.clone(), r));
            let id = egui::Id::unique(("orb_fx_control", *n));
            let resp = ui.interact(r, id, Sense::click_and_drag());
            if resp.is_pointer_button_down_on() {
                pressed[*n] = true;
            }
            let pointer = ui
                .input(|i| i.pointer.latest_pos())
                .map(|p| view.to_panel(p));
            match c.kind.as_str() {
                "toggle" if resp.clicked() => self.panel.press(&c.id, now),
                "vswitch" if resp.clicked() => {
                    let p = self.panel.switch_position(&c.id);
                    // the PCF's mode is low-pass only at 1; every other switch is 0 or 1
                    self.panel.set_switch(&c.id, 1 - p);
                }
                "repeat" if resp.clicked() => self.panel.arrow(&c.id),
                "knob" => {
                    if resp.drag_started() {
                        self.drag = Some(Drag {
                            id: c.id.clone(),
                            p0: self.panel.knob(&c.id),
                            y0: pointer.map_or(0.0, |p| p.y),
                            fine: ui.input(|i| i.modifiers.shift),
                        });
                        self.panel.held = Some(c.id.clone());
                    }
                    if resp.dragged()
                        && let (Some(d), Some(p)) = (&self.drag, pointer)
                        && d.id == c.id
                    {
                        let span = c
                            .params
                            .num("span")
                            .unwrap_or(orb_ui::skin::table::DEFAULT_KNOB_SPAN);
                        let v = behavior::knob_drag(d.p0, d.y0, p.y, span, d.fine);
                        let id = d.id.clone();
                        self.panel.set_knob(&id, v);
                    }
                }
                "fader" => {
                    let handle = c.params.num("handle").map_or(11, |h| h.round() as i32);
                    let f = Fader {
                        track: c.h.round() as i32,
                        handle,
                    };
                    if resp.drag_started()
                        && let Some(p) = pointer
                    {
                        let y = p.y - c.y;
                        let p0 = self.panel.fader(&c.id);
                        let p0 = if behavior::fader_on_handle(p0, y, &f) {
                            p0
                        } else {
                            let j = behavior::fader_jump(y, &f);
                            self.panel.set_fader(&c.id, j);
                            j
                        };
                        self.drag = Some(Drag {
                            id: c.id.clone(),
                            p0,
                            y0: p.y,
                            fine: false,
                        });
                        self.panel.held = Some(c.id.clone());
                    } else if resp.clicked()
                        && let Some(p) = pointer
                    {
                        let j = behavior::fader_jump(p.y - c.y, &f);
                        self.panel.set_fader(&c.id, j);
                    }
                    if resp.dragged()
                        && let (Some(d), Some(p)) = (&self.drag, pointer)
                        && d.id == c.id
                    {
                        let v = behavior::fader_drag(d.p0, d.y0, p.y, &f);
                        let id = d.id.clone();
                        self.panel.set_fader(&id, v);
                    }
                }
                _ => {}
            }
            if resp.drag_stopped() {
                self.drag = None;
                self.panel.held = None;
            }
        }
        self.send_events();
        // then the skin draws the state, only the section
        let lit = Lit::default();
        let hidden = |_: &str| false;
        let frame = SkinFrame {
            panel: &self.panel,
            pressed: &pressed,
            now,
            lit: &lit,
            plugin: true,
            hidden: &hidden,
            logo_t: None,
            mod_name: "",
            splash: None,
        };
        let clip = ui.clip_rect();
        ui.set_clip_rect(screen.intersect(clip));
        skin.paint(ui, &view, &frame);
        ui.set_clip_rect(clip);
    }

    /// The delay's Send, under the section.
    fn send_slider(&mut self, ui: &mut egui::Ui, area: Rect) {
        let Some(i) = self.params.defs().iter().position(|d| d.what == What::Send) else {
            return;
        };
        let mut v = self.params.param_at(i).value();
        let before = v;
        ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label("Send");
                ui.add(egui::Slider::new(&mut v, 0..=127));
            });
        });
        if v != before {
            self.set_param(i, v);
        }
    }
}

/// The effect's word in the About box.
fn effect_word(e: Effect) -> &'static str {
    match e {
        Effect::Pcf => "PCF",
        Effect::Delay => "delay",
        Effect::Distortion => "distortion",
        Effect::Compressor => "compressor",
    }
}

impl NiceEguiApp for FxApp {
    fn build(
        &mut self,
        egui_ctx: egui::Context,
        gui_context: GuiContext,
        frame: &mut Frame,
    ) -> Result<(), HandlerError> {
        frame.set_key_capture(KeyCapture::IgnoreAll);
        // egui's repaint requests through the instrument editor's clock
        let clock = RepaintClock::start({
            let n = self.notifier.clone();
            move || n.request_repaint()
        });
        let requests = clock.handle();
        egui_ctx.set_request_repaint_callback(move |info| requests.request_after(info.delay));
        self.clock = Some(clock);
        let _ = guard("build", || {
            egui_extras::install_image_loaders(&egui_ctx);
            egui_ctx.set_theme(egui::ThemePreference::Dark);
        });
        self.gui = Some(gui_context);
        self.panel = Panel::new();
        Ok(())
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut Frame) {
        let _ = guard("frame", || {
            self.frame_ui(ui);
            // the parameters may change from the host at any time
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        });
    }

    fn editor_closed(&mut self) {
        self.clock = None;
        self.gui = None;
        self.drag = None;
    }
}
