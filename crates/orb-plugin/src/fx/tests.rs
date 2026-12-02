//! The effect plugins' identities and parameters (task-351 AC #1).

use std::collections::HashSet;

use super::*;
use crate::params::SPECS;
use orb_ui::skin::Skin;

/// The ids the effect plugins' parameters have; a change of the list fails (they are
/// permanent once released, as the instrument's `tests/param_ids.txt`).
const IDS: [(Effect, &[&str]); 4] = [
    (
        Effect::Pcf,
        &[
            "fx7c0", "fx7c1", "fx7c2", "fx7c3", "fx7c4", "fx7c5", "fx7c6",
        ],
    ),
    (
        Effect::Delay,
        &["fx5c0", "fx5c1", "fx5c2", "fx5c3", "fx5c4", "fx5send"],
    ),
    (Effect::Distortion, &["fx6c0", "fx6c1", "fx6c2"]),
    (Effect::Compressor, &["fx8c0", "fx8c1", "fx8c2"]),
];

#[test]
fn the_parameter_ids_are_fixed_and_unique_across_the_five_plugins() {
    let mut all: HashSet<String> = SPECS.iter().map(|s| params::id(s.target)).collect();
    assert_eq!(all.len(), SPECS.len());
    for (e, ids) in IDS {
        let got: Vec<String> = e.params().into_iter().map(|d| d.id).collect();
        assert_eq!(got, ids, "{e:?}");
        assert!(got.len() <= MAX_PARAMS);
        for id in got {
            assert!(all.insert(id.clone()), "{id} is used twice");
        }
    }
}

/// The parameters are the instrument's effect controllers (the same ranges, defaults and
/// texts), plus the delay's Send.
#[test]
fn the_parameters_are_the_instruments_effect_controllers() {
    for e in EFFECTS {
        let d = e.device();
        for p in e.params() {
            match p.what {
                What::Ctrl(c) => {
                    let s = SPECS
                        .iter()
                        .find(|s| s.target == Target::Ctrl(d, c))
                        .expect("the instrument has the controller");
                    assert_eq!(&p.spec, s, "{e:?} {c}");
                    assert_eq!(p.name, params::name(s.target));
                }
                What::Send => {
                    assert_eq!(e, Effect::Delay);
                    assert_eq!((p.spec.min, p.spec.max), (0, 127));
                    assert_eq!(p.spec.default, SEND_DEFAULT);
                }
            }
        }
        // the plugin starts at the engine's constructor values
        let v = FxParams::new(e).values();
        for (i, p) in e.params().iter().enumerate() {
            assert_eq!(v[i], p.spec.default as i32);
        }
    }
}

#[test]
fn every_plugin_has_its_own_identity() {
    let mut clap = HashSet::from([crate::CLAP_ID.to_string()]);
    let mut vst3 = HashSet::from([crate::VST3_CLASS_ID]);
    // the instrument's Audio Unit is `aumu Rb38 Orb3`
    let mut au = HashSet::from(["Rb38"]);
    let mut names = HashSet::from([crate::NAME]);
    for e in EFFECTS {
        assert!(clap.insert(e.clap_id().to_string()));
        assert!(e.clap_id().starts_with(crate::CLAP_ID));
        assert!(vst3.insert(e.vst3_class_id()));
        assert!(au.insert(e.au_subtype()));
        assert_eq!(e.au_subtype().len(), 4);
        assert!(names.insert(e.name()));
        assert_eq!(e.clap_features()[0], ClapFeature::AudioEffect);
        assert_eq!(e.vst3_subcategories()[0], Vst3SubCategory::Fx);
    }
}

/// Each plugin's editor shows a section of the modern skin with its controllers on it.
#[test]
fn each_section_has_the_effects_controls() {
    let skin = orb_ui::skin::svg::modern();
    let ids = orb_ui::link::controls();
    for e in EFFECTS {
        let r = editor::section_rect(e);
        assert!(r.width() > 50.0 && r.height() > 50.0, "{e:?}");
        let d = e.device();
        for c in 0..e.controllers() {
            let (id, _) = ids
                .iter()
                .find(|(_, v)| **v == (d, c))
                .unwrap_or_else(|| panic!("{e:?} controller {c} has no control"));
            let ctl = skin.layout().controls.iter().find(|x| &x.id == id).unwrap();
            assert_eq!(ctl.section, e.section());
            let cr = egui::Rect::from_min_size(egui::pos2(ctl.x, ctl.y), egui::vec2(ctl.w, ctl.h));
            assert!(r.expand(0.5).contains_rect(cr), "{id} outside the section");
        }
    }
}

/// A headless window of the editor: frames of egui with pointer events.
struct Window {
    ctx: egui::Context,
    app: editor::FxApp,
    size: egui::Vec2,
    time: f64,
    shapes: usize,
    texts: Vec<String>,
}

impl Window {
    fn new(e: Effect) -> Window {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let (w, h) = editor::size(e);
        let mut win = Window {
            ctx,
            app: editor::FxApp::headless(Arc::new(FxParams::new(e))),
            size: egui::vec2(w as f32, h as f32),
            time: 0.0,
            shapes: 0,
            texts: Vec::new(),
        };
        win.frame(vec![]);
        win
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.016;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame_ui(ui));
        out.textures_delta.clear();
        self.shapes = out.shapes.len();
        self.texts = out
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect();
    }

    fn pointer(&mut self, p: egui::Pos2, pressed: Option<bool>) {
        let mut ev = vec![egui::Event::PointerMoved(p)];
        if let Some(pressed) = pressed {
            ev.push(egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        self.frame(ev);
    }

    fn click(&mut self, p: egui::Pos2) {
        self.pointer(p, None);
        self.pointer(p, Some(true));
        self.pointer(p, Some(false));
    }

    fn center(&self, id: &str) -> egui::Pos2 {
        self.app
            .control_rect(id)
            .unwrap_or_else(|| panic!("{id} drawn"))
            .center()
    }
}

/// task-351 AC #5: each editor draws its section, its controls set the parameters, and the
/// Help menu opens About.
#[test]
fn the_editor_draws_the_section_and_its_controls_set_the_parameters() {
    for e in EFFECTS {
        let mut w = Window::new(e);
        assert!(w.shapes > 10, "{e:?}: {} shapes", w.shapes);
        // the On switch turns the effect off (every effect starts on)
        let on = format!("{}.on", e.section());
        let c = w.center(&on);
        w.click(c);
        assert_eq!(w.app.take_unsent(), vec![(0, 0)], "{e:?}");
        // a knob or fader dragged up raises its controller
        let (id, want) = match e {
            Effect::Pcf => ("pcf.freq", 1),
            Effect::Delay => ("delay.feedback", 3),
            Effect::Distortion => ("dist.amount", 1),
            Effect::Compressor => ("comp.ratio", 1),
        };
        let p = w.center(id);
        w.pointer(p, None);
        w.pointer(p, Some(true));
        for k in 1..=6 {
            w.pointer(p - egui::vec2(0.0, 8.0 * k as f32), None);
        }
        w.pointer(p - egui::vec2(0.0, 48.0), Some(false));
        let set = w.app.take_unsent();
        let (i, v) = *set
            .last()
            .unwrap_or_else(|| panic!("{e:?}: {id} set nothing"));
        assert_eq!(i, want, "{e:?}");
        let default = e.params()[want].spec.default as i32;
        assert!(
            v > default,
            "{e:?}: {id} {v} after a drag up from {default}"
        );
        // Help > About
        w.app.show_about();
        // a new window is laid out in its first frame and drawn from the second
        w.frame(vec![]);
        w.frame(vec![]);
        assert!(w.app.about_is_open());
        assert!(
            w.texts.iter().any(|t| t.contains(e.name())),
            "{e:?}: About shows the name"
        );
    }
}

/// The PCF's wave arrows and the delay's steps arrows step their controller.
#[test]
fn the_arrows_step_the_wave_and_the_steps() {
    for (e, up, i) in [
        (Effect::Pcf, "pcf.pattern_up", 4),
        (Effect::Delay, "delay.steps_up", 1),
    ] {
        let mut w = Window::new(e);
        let c = w.center(up);
        w.click(c);
        let default = e.params()[i].spec.default as i32;
        assert_eq!(w.app.take_unsent(), vec![(i, default + 1)], "{e:?}");
    }
}
