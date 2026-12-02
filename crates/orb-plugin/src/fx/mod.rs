//! ReBirth's four effects as plugins of their own (task-351; this fork's addition: their CLAP
//! and Audio Unit exports): OpenRB-338 PCF, OpenRB-338 Delay, OpenRB-338 Distortion and
//! OpenRB-338 Compressor, in the same library and bundles as the instrument
//! (`docs/plugin.md` section 16).
//!
//! - Each is a stereo effect with its own VST3 class id, CLAP id and parameter ids ([`Effect`]);
//!   the ids are permanent once released.
//! - The DSP is the engine's own (`orb_engine::pcf`, `delay`, `dist`, `comp`) at 44.1 kHz in
//!   64-frame blocks ([`dsp`]); at other host rates the input is resampled to 44.1 kHz and the
//!   output back with the instrument's windowed-sinc kernel (`crate::resample`).
//! - Stereo: the PCF, the distortion and the compressor run as two independent copies, one per
//!   side, so a mono input (L = R) gives on each side the engine's mono effect. The delay takes the
//!   mono mix `(L + R) / 2` of its input, scaled by its Send, as ReBirth's mono send bus (a mono
//!   input gives exactly the input), and adds its echoes, panned by its Pan, to the dry input,
//!   which passes unchanged.
//! - Host sync: the PCF's patterns follow the host's position and tempo, and the delay's time in
//!   steps the host's tempo, as the instrument's ([`dsp`]).
//! - The editor ([`editor`]) shows the effect's section of the panel with a Help > About menu.

pub mod dsp;
pub mod editor;

use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::sync::Arc;

use nice_plug::prelude::*;
use orb_engine::song::Device;

use crate::core::HostTransport;
use crate::instance::HostParam;
use crate::params::{self, Kind, Spec, Target};

/// One of ReBirth's four effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Pcf,
    Delay,
    Distortion,
    Compressor,
}

/// The four, in the order the library exports them after the instrument.
pub const EFFECTS: [Effect; 4] = [
    Effect::Pcf,
    Effect::Delay,
    Effect::Distortion,
    Effect::Compressor,
];

/// The most parameters an effect plugin has (the PCF's seven controllers).
pub const MAX_PARAMS: usize = 7;

/// The delay plugin's Send parameter (not a controller of the delay: ReBirth's channel send),
/// its default: the whole input goes to the delay.
pub const SEND_DEFAULT: u8 = 127;

impl Effect {
    /// The engine's device whose controllers the plugin's parameters are.
    pub const fn device(self) -> Device {
        match self {
            Effect::Pcf => Device::Pcf,
            Effect::Delay => Device::Delay,
            Effect::Distortion => Device::Distortion,
            Effect::Compressor => Device::Compressor,
        }
    }

    /// The plugin's name, permanent after the first release.
    pub const fn name(self) -> &'static str {
        match self {
            Effect::Pcf => "OpenRB-338 PCF",
            Effect::Delay => "OpenRB-338 Delay",
            Effect::Distortion => "OpenRB-338 Distortion",
            Effect::Compressor => "OpenRB-338 Compressor",
        }
    }

    /// The CLAP id, permanent: the instrument's with the effect's name after it.
    pub const fn clap_id(self) -> &'static str {
        match self {
            Effect::Pcf => "io.github.pingw33n.openrb-338.pcf",
            Effect::Delay => "io.github.pingw33n.openrb-338.delay",
            Effect::Distortion => "io.github.pingw33n.openrb-338.distortion",
            Effect::Compressor => "io.github.pingw33n.openrb-338.compressor",
        }
    }

    /// The VST3 class id, a GUID made once with Python's `uuid.uuid4` (2026-12-01); it never
    /// changes: hosts find the plugin in saved projects by it.
    pub const fn vst3_class_id(self) -> [u8; 16] {
        match self {
            // 458ADBAD-2D30-41F1-8BBB-EE273BCFF774
            Effect::Pcf => [
                0x45, 0x8A, 0xDB, 0xAD, 0x2D, 0x30, 0x41, 0xF1, 0x8B, 0xBB, 0xEE, 0x27, 0x3B, 0xCF,
                0xF7, 0x74,
            ],
            // CB95E540-3CB5-42EE-AE8E-0C49B8E99182
            Effect::Delay => [
                0xCB, 0x95, 0xE5, 0x40, 0x3C, 0xB5, 0x42, 0xEE, 0xAE, 0x8E, 0x0C, 0x49, 0xB8, 0xE9,
                0x91, 0x82,
            ],
            // FB3737F1-65EB-41C2-8C74-10030E6EEAFE
            Effect::Distortion => [
                0xFB, 0x37, 0x37, 0xF1, 0x65, 0xEB, 0x41, 0xC2, 0x8C, 0x74, 0x10, 0x03, 0x0E, 0x6E,
                0xEA, 0xFE,
            ],
            // DC4FF8A1-939D-4139-B615-33A5BA30CC80
            Effect::Compressor => [
                0xDC, 0x4F, 0xF8, 0xA1, 0x93, 0x9D, 0x41, 0x39, 0xB6, 0x15, 0x33, 0xA5, 0xBA, 0x30,
                0xCC, 0x80,
            ],
        }
    }

    /// The Audio Unit's subtype code (type `aufx`, manufacturer `Orb3`, as the instrument's
    /// `aumu Rb38 Orb3`; `crates/orb-plugin/au/`), permanent.
    pub const fn au_subtype(self) -> &'static str {
        match self {
            Effect::Pcf => "RbPc",
            Effect::Delay => "RbDl",
            Effect::Distortion => "RbDs",
            Effect::Compressor => "RbCm",
        }
    }

    pub const fn clap_features(self) -> &'static [ClapFeature] {
        match self {
            Effect::Pcf => &[
                ClapFeature::AudioEffect,
                ClapFeature::Filter,
                ClapFeature::Stereo,
            ],
            Effect::Delay => &[
                ClapFeature::AudioEffect,
                ClapFeature::Delay,
                ClapFeature::Stereo,
            ],
            Effect::Distortion => &[
                ClapFeature::AudioEffect,
                ClapFeature::Distortion,
                ClapFeature::Stereo,
            ],
            Effect::Compressor => &[
                ClapFeature::AudioEffect,
                ClapFeature::Compressor,
                ClapFeature::Stereo,
            ],
        }
    }

    pub const fn vst3_subcategories(self) -> &'static [Vst3SubCategory] {
        match self {
            Effect::Pcf => &[Vst3SubCategory::Fx, Vst3SubCategory::Filter],
            Effect::Delay => &[Vst3SubCategory::Fx, Vst3SubCategory::Delay],
            Effect::Distortion => &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion],
            Effect::Compressor => &[Vst3SubCategory::Fx, Vst3SubCategory::Dynamics],
        }
    }

    /// The engine controllers the plugin has as parameters: the PCF's 0..6 (on, frequency,
    /// resonance, amount, wave, decay, mode), the delay's 0..4 (on, steps, mode, feedback,
    /// pan), the distortion's and the compressor's 0..2 (on, amount or ratio, shape or
    /// threshold). The meter bytes after them are not parameters.
    pub const fn controllers(self) -> u8 {
        match self {
            Effect::Pcf => 7,
            Effect::Delay => 5,
            Effect::Distortion | Effect::Compressor => 3,
        }
    }

    /// The panel section the editor shows (`assets/ui/layout.tsv`).
    pub const fn section(self) -> &'static str {
        match self {
            Effect::Pcf => "pcf",
            Effect::Delay => "delay",
            Effect::Distortion => "dist",
            Effect::Compressor => "comp",
        }
    }

    /// The plugin's parameters, in the host's order.
    pub fn params(self) -> Vec<FxParamDef> {
        let d = self.device();
        let mut v: Vec<FxParamDef> = (0..self.controllers())
            .map(|c| FxParamDef {
                id: format!("fx{}c{c}", d.id()),
                name: params::name(Target::Ctrl(d, c)),
                what: What::Ctrl(c),
                spec: params::effect(d, c),
            })
            .collect();
        if self == Effect::Delay {
            v.push(FxParamDef {
                id: format!("fx{}send", d.id()),
                name: "Delay Send".into(),
                what: What::Send,
                // the target only names the value's text: a plain number
                spec: Spec {
                    target: Target::Channel(0, 3),
                    kind: Kind::Value,
                    min: 0,
                    max: 127,
                    default: SEND_DEFAULT,
                },
            });
        }
        v
    }
}

/// What a parameter of an effect plugin sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// The effect's controller.
    Ctrl(u8),
    /// The delay's send level (ReBirth's channel send knob, at the channel's full level).
    Send,
}

/// One parameter of an effect plugin.
#[derive(Clone, Debug, PartialEq)]
pub struct FxParamDef {
    /// The stable id: `fx<device>c<controller>` (the instrument's `d<device>c<controller>` with
    /// another prefix, so no id is shared by two of the five plugins), and `fx5send`.
    pub id: String,
    pub name: String,
    pub what: What,
    pub spec: Spec,
}

/// A host parameter for `spec` named `name`: continuous over 0..127 as the instrument's
/// (task-275), stepped otherwise; the text is the instrument's.
fn host_param(name: &str, s: &Spec) -> HostParam {
    let spec = *s;
    let parse_spec = *s;
    if s.continuous() {
        HostParam::Continuous(
            FloatParam::new(
                name,
                s.default as f32,
                FloatRange::Linear {
                    min: s.min as f32,
                    max: s.max as f32,
                },
            )
            .with_value_to_string(Arc::new(move |x| {
                params::display(&spec, params::round(&spec, x))
            }))
            .with_string_to_value(Arc::new(move |t| {
                params::parse(&parse_spec, t).map(|v| v as f32)
            })),
            *s,
        )
    } else {
        HostParam::Stepped(
            IntParam::new(
                name,
                s.default as i32,
                IntRange::Linear {
                    min: s.min as i32,
                    max: s.max as i32,
                },
            )
            .with_value_to_string(Arc::new(move |v| params::display(&spec, v)))
            .with_string_to_value(Arc::new(move |t| params::parse(&parse_spec, t))),
        )
    }
}

/// An effect plugin's parameters. The state is the parameters alone.
pub struct FxParams {
    effect: Effect,
    defs: Vec<FxParamDef>,
    params: Vec<HostParam>,
}

impl FxParams {
    pub fn new(effect: Effect) -> Self {
        let defs = effect.params();
        let params = defs.iter().map(|d| host_param(&d.name, &d.spec)).collect();
        FxParams {
            effect,
            defs,
            params,
        }
    }

    pub fn effect(&self) -> Effect {
        self.effect
    }

    pub fn defs(&self) -> &[FxParamDef] {
        &self.defs
    }

    pub fn param_at(&self, i: usize) -> &HostParam {
        &self.params[i]
    }

    /// The integer each parameter stands for, in order (the rest 0). Atomics only.
    pub fn values(&self) -> [i32; MAX_PARAMS] {
        let mut v = [0; MAX_PARAMS];
        for (x, p) in v.iter_mut().zip(&self.params) {
            *x = p.value();
        }
        v
    }
}

// SAFETY: the parameters live as long as the object, which the plugin keeps in an `Arc`.
unsafe impl Params for FxParams {
    fn param_map(&self) -> Vec<(String, ParamPtr, String)> {
        let group = self.effect.name().to_string();
        self.defs
            .iter()
            .zip(&self.params)
            .map(|(d, p)| (d.id.clone(), p.as_ptr(), group.clone()))
            .collect()
    }
}

/// Which effect a plugin type is.
pub trait FxKind: Send + Sync + 'static {
    const EFFECT: Effect;
}

pub struct PcfKind;
pub struct DelayKind;
pub struct DistortionKind;
pub struct CompressorKind;

impl FxKind for PcfKind {
    const EFFECT: Effect = Effect::Pcf;
}
impl FxKind for DelayKind {
    const EFFECT: Effect = Effect::Delay;
}
impl FxKind for DistortionKind {
    const EFFECT: Effect = Effect::Distortion;
}
impl FxKind for CompressorKind {
    const EFFECT: Effect = Effect::Compressor;
}

/// An effect plugin instance.
pub struct FxPlugin<K: FxKind> {
    params: Arc<FxParams>,
    core: Option<dsp::FxCore>,
    kind: PhantomData<K>,
}

pub type PcfPlugin = FxPlugin<PcfKind>;
pub type DelayPlugin = FxPlugin<DelayKind>;
pub type DistortionPlugin = FxPlugin<DistortionKind>;
pub type CompressorPlugin = FxPlugin<CompressorKind>;

impl<K: FxKind> Default for FxPlugin<K> {
    fn default() -> Self {
        FxPlugin {
            params: Arc::new(FxParams::new(K::EFFECT)),
            core: None,
            kind: PhantomData,
        }
    }
}

impl<K: FxKind> FxPlugin<K> {
    pub fn fx_params(&self) -> &Arc<FxParams> {
        &self.params
    }
}

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();

impl<K: FxKind> Plugin for FxPlugin<K> {
    const NAME: &'static str = K::EFFECT.name();
    const VENDOR: &'static str = crate::VENDOR;
    const URL: &'static str = crate::URL;
    const EMAIL: &'static str = "";
    const VERSION: &'static str = orb_ui::about::VERSION;

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: Some(STEREO),
        main_output_channels: Some(STEREO),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    // the engine reads its controllers once per 64-frame block
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = nice_plug_egui::EguiEditor<editor::FxApp>;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone())
    }

    /// A fresh effect for the host's rate: every activation starts from the same state.
    fn activate(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let rate = config.sample_rate.round() as u32;
        let core = dsp::FxCore::new(K::EFFECT, rate, crate::instance::tables());
        context.set_latency_samples(core.latency());
        self.core = Some(core);
        true
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let t = context.transport();
        let transport = HostTransport {
            playing: t.playing,
            tempo: t.tempo,
            pos_beats: t.pos_beats(),
        };
        let values = self.params.values();
        match (&mut self.core, buffer.as_slice()) {
            (Some(core), [l, r, ..]) => core.process(l, r, &values, &transport),
            (_, out) => {
                for ch in out.iter_mut() {
                    ch.fill(0.0);
                }
            }
        }
        // the delay's echoes and the compressor's release go on after the input stops
        ProcessStatus::KeepAlive
    }
}

impl<K: FxKind> ClapPlugin for FxPlugin<K> {
    const CLAP_ID: &'static str = K::EFFECT.clap_id();
    const CLAP_DESCRIPTION: Option<&'static str> = Some(K::EFFECT.name());
    const CLAP_MANUAL_URL: Option<&'static str> = Some(crate::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(crate::URL);
    const CLAP_FEATURES: &'static [ClapFeature] = K::EFFECT.clap_features();
}

impl<K: FxKind> Vst3Plugin for FxPlugin<K> {
    const VST3_CLASS_ID: [u8; 16] = K::EFFECT.vst3_class_id();
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = K::EFFECT.vst3_subcategories();
}

#[cfg(test)]
mod tests;
