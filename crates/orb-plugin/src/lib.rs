//! OpenRB-338 as a VST3 and CLAP instrument plugin (milestone m-7; task-185's decisions, task-197
//! the core): the whole ReBirth (two 303s, 808, 909, effects, mixer) in one instance, on
//! nice-plug. `docs/plugin.md` describes it.
//!
//! - [`instance`]: the parameters, the state and the main thread's calls (load a song, set a mod,
//!   edit a pattern), and the UI half of the player.
//! - [`core`]: the process side, the engine in 64-frame blocks for any host buffer size.
//! - [`resample`]: the resampler for host rates other than 44.1 kHz.
//! - [`params`]: the parameter table.
//!
//! - [`editor`]: the editor, orb-ui's panel in the host's window (task-201).
//! - [`clip`] and [`drag`]: the pattern drag-out, a pattern as a MIDI clip dragged to the host
//!   (task-203).
//! - [`midi_out`]: the MIDI output of the notes the sequencers play (this fork's addition,
//!   task-332).
//! - [`fx`]: ReBirth's four effects as plugins of their own in the same library (task-351; this
//!   fork's addition: also as CLAP and Audio Unit).
//! - [`plugin_log`]: the diagnostic log (task-260), with each activation's library that a test
//!   reads to tell which copy of the plugin runs (task-244), and the editor's wgpu adapter.
//!
//! Host sync, pattern selection by notes and the Standard Mapping are task-198's ([`core`]),
//! note mode task-200's. Not yet: packaging (task-204).

pub mod clip;
pub mod core;
pub mod drag;
pub mod editor;
pub mod fx;
pub mod fx_editor;
pub mod instance;
pub mod midi_out;
pub mod params;
pub mod plugin_log;
pub mod resample;
pub mod routing;

use std::num::NonZeroU32;
use std::sync::Arc;

use nice_plug::midi::{Channel, Key, VoiceID};
use nice_plug::prelude::*;

use orb_player::midi::Message;

use crate::core::{AuxOut, Core, HostEvent, HostTransport};
use crate::instance::OrbParams;
use crate::midi_out::OutNote;

/// The plugin's name, permanent after the first release (task-185).
pub const NAME: &str = "Reboot Groovebox";
/// The vendor, permanent.
pub const VENDOR: &str = "Reboot";
/// The CLAP id, permanent.
pub const CLAP_ID: &str = "io.github.pingw33n.openrb-338";
/// The VST3 class id, the GUID EFAB08AF-B39D-4399-8A80-3DC1F84ED3D6 made once with `uuidgen`
/// (2026-11-16, task-197). It never changes: hosts find the plugin in saved projects by it.
pub const VST3_CLASS_ID: [u8; 16] = [
    0xEF, 0xAB, 0x08, 0xAF, 0xB3, 0x9D, 0x43, 0x99, 0x8A, 0x80, 0x3D, 0xC1, 0xF8, 0x4E, 0xD3, 0xD6,
];
/// The project's page.
pub const URL: &str = "https://pingw33n.github.io/OpenRB-338/";

/// The main output's name.
pub const MIX_NAME: &str = "Mix";
/// The aux outputs' names: the per-device outputs (task-256), the mixer's channels 0 to 3 in
/// order, each its channel after its inserts and before its level, pan and on switch, as
/// ReWire's channel outputs; then the drum outputs (task-300), "808 BD" .. "909 RC", each
/// an instrument's voice sum. Mono on both sides (`docs/plugin.md` section 13,
/// `docs/rewire.md` section 4; [`routing::OUTPUT_NAMES`]).
pub const OUTPUT_NAMES: [&str; core::AUX_OUTPUTS] = routing::OUTPUT_NAMES;

const STEREO: NonZeroU32 = NonZeroU32::new(2).unwrap();

/// The host MIDI messages one `process` call takes; more are dropped.
pub const MAX_EVENTS: usize = 4096;

/// One plugin instance: its parameters and main-thread state, and the process side once
/// activated.
pub struct OrbPlugin {
    params: Arc<OrbParams>,
    core: Option<Core>,
    /// The host's MIDI messages of one call ([`MAX_EVENTS`] reserved).
    events: Vec<HostEvent>,
    /// The note-offs a deactivation owes the host, sent at the next call's first frame
    /// ([`OWED`] reserved; the MIDI output, task-332).
    owed: Vec<OutNote>,
}

/// The note-offs a deactivation can owe: every key of the four channels.
const OWED: usize = 4 * 128;

impl Default for OrbPlugin {
    fn default() -> Self {
        // the earliest point of ours inside the host's createInstance (task-304)
        plugin_log::created();
        OrbPlugin {
            params: Arc::new(OrbParams::new()),
            core: None,
            events: Vec::with_capacity(MAX_EVENTS),
            owed: Vec::with_capacity(OWED),
        }
    }
}

/// A 7-bit MIDI value of nice-plug's normalized one.
fn seven_bits(v: f32) -> u8 {
    (v * 127.0).round().clamp(0.0, 127.0) as u8
}

/// The MIDI message of a nice-plug note event; `None` for the events that are not MIDI (the
/// CLAP voice and polyphonic expression events, a note of a wildcard channel or key).
pub fn midi_message(e: &NoteEvent<()>) -> Option<Message> {
    Some(match *e {
        NoteEvent::NoteOn {
            channel: Channel::Number(channel),
            key: Key::Number(note),
            velocity,
            ..
        } => Message::NoteOn {
            channel,
            note,
            velocity: seven_bits(velocity),
        },
        NoteEvent::NoteOff {
            channel: Channel::Number(channel),
            key: Key::Number(note),
            velocity,
            ..
        } => Message::NoteOff {
            channel,
            note,
            velocity: seven_bits(velocity),
        },
        NoteEvent::PolyPressure {
            channel: Channel::Number(channel),
            key: Key::Number(note),
            pressure,
            ..
        } => Message::PolyPressure {
            channel,
            note,
            pressure: seven_bits(pressure),
        },
        NoteEvent::MidiCC {
            channel, cc, value, ..
        } => Message::ControlChange {
            channel,
            controller: cc,
            value: seven_bits(value),
        },
        NoteEvent::MidiProgramChange {
            channel, program, ..
        } => Message::ProgramChange { channel, program },
        NoteEvent::MidiChannelPressure {
            channel, pressure, ..
        } => Message::ChannelPressure {
            channel,
            pressure: seven_bits(pressure),
        },
        NoteEvent::MidiPitchBend { channel, value, .. } => Message::PitchBend {
            channel,
            value: (value * 16383.0).round().clamp(0.0, 16383.0) as u16,
        },
        _ => return None,
    })
}

impl OrbPlugin {
    /// The parameters and the main thread's calls (the editor's handle).
    pub fn orb_params(&self) -> &Arc<OrbParams> {
        &self.params
    }

    /// The process side ends (a deactivation, a new activation): the notes it sent and did not
    /// end are owed to the host as note-offs at the next call.
    fn release(&mut self) {
        if let Some(core) = &mut self.core {
            let owed = &mut self.owed;
            core.release_all(|n| {
                if owed.len() < OWED {
                    owed.push(n);
                }
            });
        }
    }
}

/// nice-plug's note event of an output note ([`crate::midi_out`]).
pub fn note_event(n: OutNote) -> NoteEvent<()> {
    if n.velocity == 0 {
        NoteEvent::NoteOff {
            timing: n.frame,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(n.channel),
            key: Key::Number(n.key),
            velocity: 0.0,
        }
    } else {
        NoteEvent::NoteOn {
            timing: n.frame,
            voice_id: VoiceID::Wildcard,
            channel: Channel::Number(n.channel),
            key: Key::Number(n.key),
            velocity: n.velocity as f32 / 127.0,
        }
    }
}

impl Plugin for OrbPlugin {
    const NAME: &'static str = NAME;
    const VENDOR: &'static str = VENDOR;
    const URL: &'static str = URL;
    const EMAIL: &'static str = "";
    /// The About box's version string (`YYYY.MMDD.HHMM (<[dev-]hash[-dirty]>)`, task-291), not
    /// Cargo's `0.1.0`: the host's plugin list and the state's `version` show it.
    const VERSION: &'static str = orb_ui::about::VERSION;

    /// The stereo Mix, the four stereo per-device outputs (task-256) and the 22 stereo drum
    /// outputs after them (task-300; [`OUTPUT_NAMES`]). Hosts keep a project's routing by bus
    /// index, so new buses only ever go after the released ones.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        aux_output_ports: &[STEREO; core::AUX_OUTPUTS],
        names: PortNames {
            layout: Some("Mix and devices"),
            // nice-plug 0.4.2 names the main output after `main_input`
            // (`AudioIOLayout::main_output_name`); there is no main input to name
            main_input: Some(MIX_NAME),
            main_output: Some(MIX_NAME),
            aux_inputs: &[],
            aux_outputs: &OUTPUT_NAMES,
        },
        ..AudioIOLayout::const_default()
    }];

    // notes select patterns (channels 1..4); the Standard Mapping also takes control changes
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    // the notes the sequencers play (this fork's MIDI output, task-332; `crate::midi_out`): an
    // event output beside the audio buses, which do not change
    const MIDI_OUTPUT: MidiConfig = MidiConfig::Basic;
    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type Editor = editor::OrbEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    /// A state of the released build restores its 0..127 values into the continuous
    /// parameters (task-275, [`instance::migrate_state`]).
    fn filter_state(state: &mut PluginState) {
        instance::migrate_state(state);
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        Some(editor::OrbEditor::new(self.params.clone()))
    }

    /// A fresh player and engine from the state and the parameters, for the host's rate: every
    /// activation starts from the same state, so an offline bounce does not depend on what
    /// played before it.
    fn activate(
        &mut self,
        _layout: &AudioIOLayout,
        config: &BufferConfig,
        context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let rate = config.sample_rate.round() as u32;
        // which library runs, for a test that drives a real host (only with the plugin log on;
        // task-244, task-260)
        plugin_log::activated(rate);
        // the old player is dropped here, on the main thread; the notes it sent end at the next
        // call
        self.release();
        self.core = None;
        let core = instance::core(&self.params, rate);
        context.set_latency_samples(core.latency());
        self.core = Some(core);
        true
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // the host's MIDI, into the buffer made at construction (no allocation: a message past
        // its capacity is dropped)
        self.events.clear();
        while let Some(e) = context.next_event() {
            if let Some(m) = midi_message(&e)
                && self.events.len() < self.events.capacity()
            {
                self.events.push(HostEvent {
                    frame: e.timing(),
                    message: m,
                });
            }
        }
        let t = context.transport();
        let transport = HostTransport {
            playing: t.playing,
            tempo: t.tempo,
            pos_beats: t.pos_beats(),
        };
        let values = self.params.values();
        // the aux outputs the host gave buffers for: nice-plug gives an empty slice for a bus
        // without one (`wrapper/util/buffer_management.rs`), which is skipped
        let mut buses: AuxOut = [const { None }; core::AUX_OUTPUTS];
        for (slot, b) in buses.iter_mut().zip(aux.outputs.iter_mut()) {
            if let [l, r, ..] = b.as_slice()
                && !l.is_empty()
                && !r.is_empty()
            {
                *slot = Some([&mut **l, &mut **r]);
            }
        }
        let out = buffer.as_slice();
        match (&mut self.core, out) {
            (Some(core), [l, r, ..]) => {
                core.process_aux(l, r, &mut buses, &values, &transport, &self.events)
            }
            (_, out) => {
                for ch in out.iter_mut() {
                    ch.fill(0.0);
                }
                for [l, r] in buses.iter_mut().flatten() {
                    l.fill(0.0);
                    r.fill(0.0);
                }
            }
        }
        // the MIDI output: what a deactivation owes first, then the call's notes
        for n in self.owed.drain(..) {
            let _ = context.try_send_event(note_event(n));
        }
        if let Some(core) = &mut self.core {
            core.midi_out(|n| {
                let _ = context.try_send_event(note_event(n));
            });
        }
        ProcessStatus::KeepAlive
    }

    /// The notes sent and not ended are owed to the host as note-offs at the next call.
    fn deactivate(&mut self) {
        self.release();
    }
}

impl ClapPlugin for OrbPlugin {
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Reboot Groovebox, built on OpenRB-338");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = Some(URL);
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::Instrument,
        ClapFeature::Synthesizer,
        ClapFeature::Stereo,
    ];
}

impl Vst3Plugin for OrbPlugin {
    const VST3_CLASS_ID: [u8; 16] = VST3_CLASS_ID;
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

use fx::{CompPlugin, DelayPlugin, DistPlugin, PcfPlugin};

// The instrument first: hosts and the Audio Unit wrapper know it by its index 0 too. The CLAP
// export, of the instrument and the four effects, is this fork's (upstream exports VST3 only).
nice_export_clap!(OrbPlugin, PcfPlugin, DistPlugin, DelayPlugin, CompPlugin);
nice_export_vst3!(OrbPlugin, PcfPlugin, DistPlugin, DelayPlugin, CompPlugin);
