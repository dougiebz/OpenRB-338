//! task-197 AC #1 and #2: the plugin library exports a CLAP and a VST3 entry with the plugin's
//! identity, and a host that loads it through the CLAP API, restores a state with a song and
//! pattern mode, activates it at 44.1 kHz and processes with the host playing, gets the pattern
//! playback: the
//! same samples as the process side run directly.
//!
//! The test builds the library (`cargo build -p orb-plugin --lib`, the cdylib the bundles hold;
//! `cargo xtask bundle orb-plugin` lays out the bundles from the same file) and loads it with the
//! dynamic loader. It is a minimal host of its own; loading in Reaper and the validators is
//! task-204's.

mod common;

use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::{
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_NOTE_ON, CLAP_EVENT_PARAM_VALUE, CLAP_EVENT_TRANSPORT,
    CLAP_TRANSPORT_HAS_TEMPO, CLAP_TRANSPORT_IS_PLAYING, clap_event_header, clap_event_note,
    clap_event_param_value, clap_event_transport, clap_input_events, clap_output_events,
};
use clap_sys::ext::audio_ports::{
    CLAP_AUDIO_PORT_IS_MAIN, CLAP_EXT_AUDIO_PORTS, clap_audio_port_info, clap_plugin_audio_ports,
};
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_plugin_latency};
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_plugin_state};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use common::{activate, host, with_song};
use nice_plug::prelude::{Params, Vst3Plugin};
use orb_plugin::{OrbPlugin, params};

/// The plugin library, built once per test process.
fn library() -> &'static PathBuf {
    static LIB: OnceLock<PathBuf> = OnceLock::new();
    LIB.get_or_init(|| {
        let root = common::root();
        let release = !cfg!(debug_assertions);
        let mut cmd = std::process::Command::new(env!("CARGO"));
        cmd.args(["build", "-p", "orb-plugin", "--lib"])
            .current_dir(&root);
        if release {
            cmd.arg("--release");
        }
        assert!(cmd.status().unwrap().success(), "cargo build -p orb-plugin");
        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        target
            .join(if release { "release" } else { "debug" })
            .join(format!(
                "{}orb_plugin{}",
                std::env::consts::DLL_PREFIX,
                std::env::consts::DLL_SUFFIX
            ))
    })
}

fn load() -> libloading::Library {
    unsafe { libloading::Library::new(library()) }.expect("the plugin library loads")
}

/// A new instance of class `cid` of factory `f` with interface `iid`, created one at a time in
/// the process, as on a host that creates them on one main (UI) thread (task-302).
///
/// The tests run in parallel threads, and nice-plug's VST3 `createInstance` registers a window
/// class for its Windows event loop named `nice-event-loop-{QueryPerformanceCounter ticks}`
/// (nice-plug 0.4.2 `src/event_loop/windows.rs:78-94`). The counter runs at 10 MHz, so two
/// threads that create an instance in the same 100 ns register the same name; the second
/// `RegisterClassExA` fails with ERROR_CLASS_ALREADY_EXISTS (1410), and nice-plug's
/// `assert_ne!` inside the `extern "system"` entry aborts the process. The threads leave
/// `library()`'s `OnceLock` (the in-test cargo build) together, so their calls come within
/// microseconds of each other. On the test machine, 6 runs in 100 aborted this way.
unsafe fn create_instance(
    f: *mut vst3::Steinberg::IPluginFactory,
    cid: &vst3::Steinberg::TUID,
    iid: &vst3::Steinberg::TUID,
) -> *mut c_void {
    static MAIN_THREAD: Mutex<()> = Mutex::new(());
    let _main = MAIN_THREAD.lock().unwrap_or_else(|e| e.into_inner());
    let mut obj: *mut c_void = null_mut();
    unsafe {
        let vt = &*(*f).vtbl;
        assert_eq!(
            (vt.createInstance)(f, cid.as_ptr(), iid.as_ptr(), &mut obj),
            vst3::Steinberg::kResultOk
        );
    }
    obj
}

fn text(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn chars(b: &[c_char]) -> String {
    let b: Vec<u8> = b
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&b).into_owned()
}

unsafe extern "C" fn host_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}
unsafe extern "C" fn host_request(_: *const clap_host) {}

unsafe extern "C" fn no_events(_: *const clap_input_events) -> u32 {
    0
}
unsafe extern "C" fn no_event(_: *const clap_input_events, _: u32) -> *const clap_event_header {
    null()
}
unsafe extern "C" fn drop_event(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

/// A state blob read by the plugin.
struct Reader {
    data: Vec<u8>,
    pos: usize,
}

unsafe extern "C" fn read(s: *const clap_istream, buf: *mut c_void, size: u64) -> i64 {
    let r = unsafe { &mut *((*s).ctx as *mut Reader) };
    let n = (size as usize).min(r.data.len() - r.pos);
    unsafe {
        std::ptr::copy_nonoverlapping(r.data[r.pos..].as_ptr(), buf as *mut u8, n);
    }
    r.pos += n;
    n as i64
}

/// nice-plug's CLAP state of an instance: the length (u64, little-endian), then the
/// `PluginState` as JSON, its parameters by id and its persisted fields.
fn state_blob(p: &orb_plugin::instance::OrbParams) -> Vec<u8> {
    let params: BTreeMap<String, serde_json::Value> = p
        .ids()
        .iter()
        .zip(p.values())
        .map(|(id, v)| (id.clone(), serde_json::json!({ "i32": v })))
        .collect();
    let fields: BTreeMap<String, String> = p.serialize_fields();
    let json = serde_json::to_vec(&serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "params": params,
        "fields": fields,
    }))
    .unwrap();
    let mut blob = (json.len() as u64).to_le_bytes().to_vec();
    blob.extend(json);
    blob
}

/// The per-device output buses a host gives the plugin besides the main one (task-256): each
/// stereo, `frames` long. A host passes every bus the plugin declares (nice-plug reads the
/// buffers of all of them).
struct Aux {
    chans: Vec<Vec<f32>>,
}

impl Aux {
    fn new(frames: usize) -> Aux {
        Aux {
            chans: vec![vec![0f32; frames]; 2 * orb_plugin::core::AUX_OUTPUTS],
        }
    }

    /// The channel pointers of the buses from frame `pos`.
    fn ptrs(&mut self, pos: usize) -> [[*mut f32; 2]; orb_plugin::core::AUX_OUTPUTS] {
        let mut it = self.chans.iter_mut();
        std::array::from_fn(|_| {
            let (l, r) = (it.next().unwrap(), it.next().unwrap());
            [l[pos..].as_mut_ptr(), r[pos..].as_mut_ptr()]
        })
    }

    /// Bus `c`, interleaved.
    fn bus(&self, c: usize) -> Vec<f32> {
        let (l, r) = (&self.chans[2 * c], &self.chans[2 * c + 1]);
        l.iter().zip(r).flat_map(|(&a, &b)| [a, b]).collect()
    }
}

/// A CLAP stereo buffer of the channel pointers `chans`.
fn clap_stereo(chans: &mut [*mut f32; 2]) -> clap_audio_buffer {
    clap_audio_buffer {
        data32: chans.as_mut_ptr(),
        data64: null_mut(),
        channel_count: 2,
        latency: 0,
        constant_mask: 0,
    }
}

/// The CLAP tests init and deinit the one entry of the library: one at a time.
static CLAP_ENTRY: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn the_clap_entry_has_the_identity_and_plays_a_restored_song() {
    const FRAMES: usize = 30_000;
    const BUF: usize = 512;
    let _entry = CLAP_ENTRY.lock().unwrap_or_else(|e| e.into_inner());
    let lib = load();
    let entry: libloading::Symbol<*const clap_plugin_entry> =
        unsafe { lib.get(b"clap_entry\0") }.unwrap();
    let entry = unsafe { &**entry };
    let path = CString::new(library().to_string_lossy().as_bytes()).unwrap();
    unsafe {
        assert!((entry.init.unwrap())(path.as_ptr()));
        let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            as *const clap_plugin_factory;
        assert!(!factory.is_null());
        let f = &*factory;
        // the instrument first, then the four effect plugins (task-351, tests/fx_plugins.rs)
        assert_eq!((f.get_plugin_count.unwrap())(factory), 5);
        let d = &*(f.get_plugin_descriptor.unwrap())(factory, 0);
        assert_eq!(text(d.id), "io.github.pingw33n.openrb-338");
        assert_eq!(text(d.name), "Reboot Groovebox");
        assert_eq!(text(d.vendor), "Reboot");
        assert_eq!(text(d.url), "https://pingw33n.github.io/OpenRB-338/");
        let mut features = Vec::new();
        let mut fp = d.features;
        while !(*fp).is_null() {
            features.push(text(*fp));
            fp = fp.add(1);
        }
        // task-185: Instrument|Synth; stereo is the port layout
        assert_eq!(features, ["instrument", "synthesizer", "stereo"]);

        let host_info = clap_host {
            clap_version: CLAP_VERSION,
            host_data: null_mut(),
            name: c"orb-plugin test".as_ptr(),
            vendor: c"OpenRB-338".as_ptr(),
            url: c"".as_ptr(),
            version: c"0".as_ptr(),
            get_extension: Some(host_extension),
            request_restart: Some(host_request),
            request_process: Some(host_request),
            request_callback: Some(host_request),
        };
        let plugin = (f.create_plugin.unwrap())(factory, &host_info, d.id);
        assert!(!plugin.is_null());
        let pl = &*plugin;
        assert!((pl.init.unwrap())(plugin));

        // task-256, task-300: the Mix and every aux output (devices, then drums), stereo, no input
        let ports = (pl.get_extension.unwrap())(plugin, CLAP_EXT_AUDIO_PORTS.as_ptr())
            as *const clap_plugin_audio_ports;
        assert!(!ports.is_null());
        let ports = &*ports;
        assert_eq!((ports.count.unwrap())(plugin, true), 0);
        let count = 1 + orb_plugin::OUTPUT_NAMES.len() as u32;
        assert_eq!((ports.count.unwrap())(plugin, false), count);
        let mut names = Vec::new();
        for i in 0..count {
            let mut info: clap_audio_port_info = std::mem::zeroed();
            assert!((ports.get.unwrap())(plugin, i, false, &mut info));
            assert_eq!(info.channel_count, 2);
            assert_eq!(text(info.port_type), "stereo");
            assert_eq!(info.flags & CLAP_AUDIO_PORT_IS_MAIN != 0, i == 0);
            names.push(chars(&info.name));
        }
        let want: Vec<String> = std::iter::once("Mix")
            .chain(orb_plugin::OUTPUT_NAMES)
            .map(String::from)
            .collect();
        assert_eq!(names, want);

        // the state of an instance with a song in pattern mode
        let song = with_song("full_mix");
        let state = (pl.get_extension.unwrap())(plugin, CLAP_EXT_STATE.as_ptr())
            as *const clap_plugin_state;
        assert!(!state.is_null());
        let mut reader = Reader {
            data: state_blob(&song),
            pos: 0,
        };
        let stream = clap_istream {
            ctx: &mut reader as *mut Reader as *mut c_void,
            read: Some(read),
        };
        assert!(((*state).load.unwrap())(plugin, &stream), "the state loads");

        assert!((pl.activate.unwrap())(plugin, 44_100.0, 1, BUF as u32));
        let latency = (pl.get_extension.unwrap())(plugin, CLAP_EXT_LATENCY.as_ptr())
            as *const clap_plugin_latency;
        assert_eq!(((*latency).get.unwrap())(plugin), 64);
        assert!((pl.start_processing.unwrap())(plugin));
        let (mut l, mut r) = (vec![0f32; FRAMES], vec![0f32; FRAMES]);
        let in_events = clap_input_events {
            ctx: null_mut(),
            size: Some(no_events),
            get: Some(no_event),
        };
        let out_events = clap_output_events {
            ctx: null_mut(),
            try_push: Some(drop_event),
        };
        // the host plays, without a tempo or a position: pattern mode plays the song
        // free-running at its tempo (common::PLAYING)
        let transport = clap_event_transport {
            header: clap_event_header {
                size: std::mem::size_of::<clap_event_transport>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_TRANSPORT,
                flags: 0,
            },
            flags: CLAP_TRANSPORT_IS_PLAYING,
            song_pos_beats: 0,
            song_pos_seconds: 0,
            tempo: 0.0,
            tempo_inc: 0.0,
            loop_start_beats: 0,
            loop_end_beats: 0,
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: 0,
            bar_number: 0,
            tsig_num: 4,
            tsig_denom: 4,
        };
        let mut aux = Aux::new(FRAMES);
        let mut pos = 0;
        while pos < FRAMES {
            let n = BUF.min(FRAMES - pos);
            let mut chans = [l[pos..].as_mut_ptr(), r[pos..].as_mut_ptr()];
            let mut ap = aux.ptrs(pos);
            // the Mix, then every aux bus (task-256, task-300)
            let mut out: Vec<_> = std::iter::once(clap_stereo(&mut chans))
                .chain(ap.iter_mut().map(clap_stereo))
                .collect();
            let p = clap_process {
                steady_time: pos as i64,
                frames_count: n as u32,
                transport: &transport,
                audio_inputs: null(),
                audio_outputs: out.as_mut_ptr(),
                audio_inputs_count: 0,
                audio_outputs_count: out.len() as u32,
                in_events: &in_events,
                out_events: &out_events,
            };
            assert_ne!((pl.process.unwrap())(plugin, &p), CLAP_PROCESS_ERROR);
            pos += n;
        }
        (pl.stop_processing.unwrap())(plugin);
        (pl.deactivate.unwrap())(plugin);
        (pl.destroy.unwrap())(plugin);
        (entry.deinit.unwrap())();

        let got: Vec<f32> = l.into_iter().zip(r).flat_map(|(a, b)| [a, b]).collect();
        assert!(common::peak(&got) > 0.05, "the song plays");
        let want = host(&song, &mut activate(&song, 44_100), FRAMES, BUF, &[]);
        let first = want.iter().zip(&got).position(|(a, b)| a != b);
        assert_eq!(first, None, "first difference at sample {first:?}");
        // task-256: every device of the song sounds on its own bus
        for c in 0..orb_plugin::core::DEVICE_OUTPUTS {
            assert!(common::peak(&aux.bus(c)) > 0.01, "bus {c} sounds");
        }
    }
}

/// task-226: a note at frame 0 of the call where the host plays first.
const NOTE_VELOCITY: u8 = 100;
/// The frames after the host starts.
const NOTE_FRAMES: usize = 8_192;
const NOTE_BUF: usize = 512;
const NOTE_BPM: f64 = 120.0;

/// One run of a wrapper test at host rate `rate`: `stopped` frames with the host stopped, in
/// calls of [`NOTE_BUF`] frames and the rest (0: an offline render, the first call after the
/// activation plays; more: a realtime start), then the host plays, in calls of [`NOTE_BUF`],
/// with the note `key` on `channel` (0-based) at frame 0 of its first call.
#[derive(Clone, Copy, Debug)]
struct FirstNote {
    rate: u32,
    stopped: usize,
    channel: u8,
    key: u8,
}

const fn first_note(rate: u32, stopped: usize, channel: u8, key: u8) -> FirstNote {
    FirstNote {
        rate,
        stopped,
        channel,
        key,
    }
}

/// The 808's bass drum, the 909's and 303-1's C, in an offline render and in a realtime start
/// after a stopped stretch of whole blocks (8192 frames) and of a part of one (7777 frames: the
/// user's live case of round 3, the 909's bass drum at 48 kHz, whose attack was cut).
const FIRST_NOTES: [FirstNote; 8] = [
    first_note(44_100, 0, 2, 36),
    first_note(44_100, 0, 0, 36),
    first_note(44_100, 8_192, 2, 36),
    first_note(44_100, 8_192, 0, 36),
    first_note(44_100, 7_777, 3, 36),
    first_note(48_000, 0, 3, 36),
    first_note(48_000, 7_777, 3, 36),
    first_note(48_000, 7_777, 0, 36),
];

impl FirstNote {
    /// The host frames of the run.
    fn frames(&self) -> usize {
        self.stopped + NOTE_FRAMES
    }

    /// The frames of the call that starts at host frame `pos`.
    fn len_at(&self, pos: usize) -> usize {
        if pos < self.stopped {
            NOTE_BUF.min(self.stopped - pos)
        } else {
            NOTE_BUF.min(self.frames() - pos)
        }
    }

    /// Whether the host plays in the call that starts at host frame `pos`.
    fn playing(&self, pos: usize) -> bool {
        pos >= self.stopped
    }

    /// Whether the call that starts at host frame `pos` carries the note.
    fn note_at(&self, pos: usize) -> bool {
        pos == self.stopped
    }

    /// A new instance (note mode) activated at `rate`, a host at 120 BPM that reports no
    /// position, through the process side directly; and its latency.
    fn reference(&self) -> (Vec<f32>, usize) {
        use orb_player::midi::Message;
        use orb_plugin::core::{HostEvent, HostTransport};
        let p = orb_plugin::instance::OrbParams::new();
        let mut core = activate(&p, self.rate);
        let note = [HostEvent {
            frame: 0,
            message: Message::NoteOn {
                channel: self.channel,
                note: self.key,
                velocity: NOTE_VELOCITY,
            },
        }];
        let frames = self.frames();
        let (mut l, mut r) = (vec![0f32; frames], vec![0f32; frames]);
        let mut pos = 0;
        while pos < frames {
            let n = self.len_at(pos);
            let t = HostTransport {
                playing: self.playing(pos),
                tempo: Some(NOTE_BPM),
                pos_beats: None,
            };
            let ev: &[HostEvent] = if self.note_at(pos) { &note } else { &[] };
            core.process_with(
                &mut l[pos..pos + n],
                &mut r[pos..pos + n],
                &p.values(),
                &t,
                ev,
            );
            pos += n;
        }
        let latency = core.latency() as usize;
        let out = l.into_iter().zip(r).flat_map(|(a, b)| [a, b]).collect();
        (out, latency)
    }

    /// A wrapper's output compared with [`FirstNote::reference`]: the note sounds (it was lost
    /// in an offline render before task-226), nothing of it comes before the play start after
    /// the latency compensation (where the host drops it: the cut attack of round 3), and the
    /// samples are the process side's.
    fn check(&self, what: &str, l: Vec<f32>, r: Vec<f32>) {
        let got: Vec<f32> = l.into_iter().zip(r).flat_map(|(a, b)| [a, b]).collect();
        let (want, latency) = self.reference();
        let start = self.stopped + latency;
        let (early, heard) = (
            common::peak(&got[..2 * start]),
            common::peak(&got[2 * start..]),
        );
        assert!(heard > 0.1, "{what} {self:?}: the note at frame 0 sounds");
        // at 44.1 kHz nothing; resampled, the kernel's pre-ringing at most
        let most = if self.rate == 44_100 { 0.0 } else { 1e-3 };
        assert!(
            early <= most,
            "{what} {self:?}: {early} before the play start"
        );
        let first = want.iter().zip(&got).position(|(a, b)| a != b);
        assert_eq!(
            first, None,
            "{what} {self:?}: first difference at sample {first:?}"
        );
    }
}

/// The input events of a CLAP `process` call: `ctx` is a `Vec<clap_event_note>`.
unsafe extern "C" fn notes_size(l: *const clap_input_events) -> u32 {
    unsafe { (*((*l).ctx as *const Vec<clap_event_note>)).len() as u32 }
}
unsafe extern "C" fn notes_get(l: *const clap_input_events, i: u32) -> *const clap_event_header {
    let notes = unsafe { &*((*l).ctx as *const Vec<clap_event_note>) };
    &notes[i as usize].header
}

/// task-226 through the CLAP wrapper: an offline render as Reaper starts it (activate, then
/// `process` from steady time 0 with the transport playing and a note-on at time 0), and a
/// realtime start (stopped calls, then the transport plays with a note-on at time 0 of that
/// call), the cases of [`FIRST_NOTES`].
#[test]
fn a_note_at_frame_0_of_the_first_playing_clap_call_sounds() {
    let _entry = CLAP_ENTRY.lock().unwrap_or_else(|e| e.into_inner());
    let lib = load();
    let entry: libloading::Symbol<*const clap_plugin_entry> =
        unsafe { lib.get(b"clap_entry\0") }.unwrap();
    let entry = unsafe { &**entry };
    let path = CString::new(library().to_string_lossy().as_bytes()).unwrap();
    unsafe {
        assert!((entry.init.unwrap())(path.as_ptr()));
        let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            as *const clap_plugin_factory;
        for case in FIRST_NOTES {
            let (l, r) = clap_first_note(factory, case);
            case.check("CLAP", l, r);
        }
        (entry.deinit.unwrap())();
    }
}

/// One [`FirstNote`] run in a new CLAP instance of `factory`.
unsafe fn clap_first_note(
    factory: *const clap_plugin_factory,
    case: FirstNote,
) -> (Vec<f32>, Vec<f32>) {
    let frames = case.frames();
    let (mut l, mut r) = (vec![0f32; frames], vec![0f32; frames]);
    let mut aux = Aux::new(frames);
    unsafe {
        let f = &*factory;
        let d = &*(f.get_plugin_descriptor.unwrap())(factory, 0);
        let host_info = clap_host {
            clap_version: CLAP_VERSION,
            host_data: null_mut(),
            name: c"orb-plugin test".as_ptr(),
            vendor: c"OpenRB-338".as_ptr(),
            url: c"".as_ptr(),
            version: c"0".as_ptr(),
            get_extension: Some(host_extension),
            request_restart: Some(host_request),
            request_process: Some(host_request),
            request_callback: Some(host_request),
        };
        let plugin = (f.create_plugin.unwrap())(factory, &host_info, d.id);
        let pl = &*plugin;
        assert!((pl.init.unwrap())(plugin));
        assert!((pl.activate.unwrap())(
            plugin,
            case.rate as f64,
            1,
            NOTE_BUF as u32
        ));
        assert!((pl.start_processing.unwrap())(plugin));
        let note = clap_event_note {
            header: clap_event_header {
                size: std::mem::size_of::<clap_event_note>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_NOTE_ON,
                flags: 0,
            },
            note_id: -1,
            port_index: 0,
            channel: case.channel as i16,
            key: case.key as i16,
            velocity: NOTE_VELOCITY as f64 / 127.0,
        };
        let out_events = clap_output_events {
            ctx: null_mut(),
            try_push: Some(drop_event),
        };
        let mut transport = clap_event_transport {
            header: clap_event_header {
                size: std::mem::size_of::<clap_event_transport>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_TRANSPORT,
                flags: 0,
            },
            flags: CLAP_TRANSPORT_IS_PLAYING | CLAP_TRANSPORT_HAS_TEMPO,
            song_pos_beats: 0,
            song_pos_seconds: 0,
            tempo: NOTE_BPM,
            tempo_inc: 0.0,
            loop_start_beats: 0,
            loop_end_beats: 0,
            loop_start_seconds: 0,
            loop_end_seconds: 0,
            bar_start: 0,
            bar_number: 0,
            tsig_num: 4,
            tsig_denom: 4,
        };
        let mut pos = 0;
        while pos < frames {
            let n = case.len_at(pos);
            transport.flags = if case.playing(pos) {
                CLAP_TRANSPORT_IS_PLAYING | CLAP_TRANSPORT_HAS_TEMPO
            } else {
                CLAP_TRANSPORT_HAS_TEMPO
            };
            let mut notes: Vec<clap_event_note> = if case.note_at(pos) {
                vec![note]
            } else {
                Vec::new()
            };
            let in_events = clap_input_events {
                ctx: &mut notes as *mut Vec<clap_event_note> as *mut c_void,
                size: Some(notes_size),
                get: Some(notes_get),
            };
            let mut chans = [l[pos..].as_mut_ptr(), r[pos..].as_mut_ptr()];
            let mut ap = aux.ptrs(pos);
            // the Mix, then every aux bus (task-256, task-300)
            let mut out: Vec<_> = std::iter::once(clap_stereo(&mut chans))
                .chain(ap.iter_mut().map(clap_stereo))
                .collect();
            let p = clap_process {
                steady_time: pos as i64,
                frames_count: n as u32,
                transport: &transport,
                audio_inputs: null(),
                audio_outputs: out.as_mut_ptr(),
                audio_inputs_count: 0,
                audio_outputs_count: out.len() as u32,
                in_events: &in_events,
                out_events: &out_events,
            };
            assert_ne!((pl.process.unwrap())(plugin, &p), CLAP_PROCESS_ERROR);
            pos += n;
        }
        (pl.stop_processing.unwrap())(plugin);
        (pl.deactivate.unwrap())(plugin);
        (pl.destroy.unwrap())(plugin);
    }
    (l, r)
}

/// The event list of a VST3 `process` call.
struct Events(std::cell::RefCell<Vec<vst3::Steinberg::Vst::Event>>);

impl vst3::Class for Events {
    type Interfaces = (vst3::Steinberg::Vst::IEventList,);
}

impl vst3::Steinberg::Vst::IEventListTrait for Events {
    unsafe fn getEventCount(&self) -> i32 {
        self.0.borrow().len() as i32
    }

    unsafe fn getEvent(&self, index: i32, e: *mut vst3::Steinberg::Vst::Event) -> i32 {
        match self.0.borrow().get(index as usize) {
            Some(&ev) => {
                unsafe { *e = ev };
                vst3::Steinberg::kResultOk
            }
            None => vst3::Steinberg::kInvalidArgument,
        }
    }

    unsafe fn addEvent(&self, _e: *mut vst3::Steinberg::Vst::Event) -> i32 {
        vst3::Steinberg::kResultFalse
    }
}

/// task-226 through the VST3 wrapper: an offline render (`setupProcessing` in offline mode,
/// `setActive`, `setProcessing`, then `process` with the playing flag in the first block's
/// `processContext` and a note-on at sample offset 0), and a realtime start (realtime mode,
/// stopped blocks, then the playing flag with a note-on at offset 0 of that block), the cases of
/// [`FIRST_NOTES`].
#[test]
fn a_note_at_frame_0_of_the_first_playing_vst3_block_sounds() {
    use vst3::Steinberg::kResultOk;
    use vst3::Steinberg::{IPluginFactory, IPluginFactory2, IPluginFactory2_iid, PClassInfo2};

    let lib = load();
    let get: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
        unsafe { lib.get(b"GetPluginFactory\0") }.unwrap();
    unsafe {
        let f = get();
        let vt = &*(*f).vtbl;
        let mut f2: *mut c_void = null_mut();
        assert_eq!(
            (vt.base.queryInterface)(f as *mut _, &IPluginFactory2_iid, &mut f2),
            kResultOk
        );
        let f2 = f2 as *mut IPluginFactory2;
        let mut ci: PClassInfo2 = std::mem::zeroed();
        assert_eq!(((*(*f2).vtbl).getClassInfo2)(f2, 0, &mut ci), kResultOk);
        for case in FIRST_NOTES {
            let (l, r) = vst3_first_note(f, &ci, case);
            case.check("VST3", l, r);
        }
        ((*(*f2).vtbl).base.base.release)(f2 as *mut _);
        (vt.base.release)(f as *mut _);
    }
}

/// One [`FirstNote`] run in a new VST3 instance of class `ci` of factory `f`: offline mode
/// without stopped blocks, realtime mode with them.
unsafe fn vst3_first_note(
    f: *mut vst3::Steinberg::IPluginFactory,
    ci: &vst3::Steinberg::PClassInfo2,
    case: FirstNote,
) -> (Vec<f32>, Vec<f32>) {
    use vst3::Steinberg::Vst::{
        AudioBusBuffers, AudioBusBuffers__type0, BusDirections_, BusInfo, BusTypes_, Event,
        Event_::EventTypes_, Event__type0, IAudioProcessor, IAudioProcessorTrait, IComponent,
        IComponentTrait, IEventList, MediaTypes_, NoteOnEvent, ProcessContext,
        ProcessContext_::StatesAndFlags_, ProcessData, ProcessModes_, ProcessSetup,
        SymbolicSampleSizes_,
    };
    use vst3::Steinberg::{IPluginBaseTrait, kResultOk};
    use vst3::{ComPtr, ComWrapper};

    let frames = case.frames();
    let (mut l, mut r) = (vec![0f32; frames], vec![0f32; frames]);
    let mut aux = Aux::new(frames);
    let mode: i32 = if case.stopped == 0 {
        ProcessModes_::kOffline as _
    } else {
        ProcessModes_::kRealtime as _
    };
    unsafe {
        let obj = create_instance(f, &ci.cid, &vst3::Steinberg::Vst::IComponent_iid);
        let component = ComPtr::<IComponent>::from_raw(obj as *mut IComponent).unwrap();
        assert_eq!(component.initialize(null_mut()), kResultOk);
        // task-256: the main Mix bus and the four per-device aux buses, stereo; task-300:
        // the 22 per-drum aux buses
        // `as _`: the vst3 enum constants are i32 on Windows and u32 elsewhere, and clippy's
        // unnecessary_cast rejects `as i32` on Windows
        let audio: vst3::Steinberg::Vst::MediaType = MediaTypes_::kAudio as _;
        let output: vst3::Steinberg::Vst::BusDirection = BusDirections_::kOutput as _;
        assert_eq!(component.getBusCount(audio, output), 27);
        let mut names = Vec::new();
        for i in 0..27 {
            let mut info: BusInfo = std::mem::zeroed();
            assert_eq!(component.getBusInfo(audio, output, i, &mut info), kResultOk);
            assert_eq!(info.channelCount, 2);
            let kmain: vst3::Steinberg::Vst::BusType = BusTypes_::kMain as _;
            let main = info.busType == kmain;
            assert_eq!(main, i == 0);
            let n = info.name.iter().position(|&c| c == 0).unwrap();
            names.push(String::from_utf16(&info.name[..n]).unwrap());
        }
        // task-300: the 22 drum outputs after the released four, which keep their buses
        let mut want = vec!["Mix", "303-1", "303-2", "808", "909"];
        for m in ["808", "909"] {
            let drums = if m == "808" {
                "BD SD LT MT HT RS CP CB OH CH CY"
            } else {
                "BD SD LT MT HT RS CP CH OH CC RC"
            };
            want.extend(drums.split(' ').map(|d| &*format!("{m} {d}").leak()));
        }
        assert_eq!(names, want);
        let processor = component.cast::<IAudioProcessor>().unwrap();
        let mut setup = ProcessSetup {
            processMode: mode,
            symbolicSampleSize: SymbolicSampleSizes_::kSample32 as _,
            maxSamplesPerBlock: NOTE_BUF as i32,
            sampleRate: case.rate as f64,
        };
        assert_eq!(processor.setupProcessing(&mut setup), kResultOk);
        assert_eq!(component.setActive(1), kResultOk);
        assert_eq!(processor.setProcessing(1), kResultOk);

        let mut note: Event = std::mem::zeroed();
        note.r#type = EventTypes_::kNoteOnEvent as u16;
        note.__field0 = Event__type0 {
            noteOn: NoteOnEvent {
                channel: case.channel as i16,
                pitch: case.key as i16,
                tuning: 0.0,
                velocity: NOTE_VELOCITY as f32 / 127.0,
                length: 0,
                noteId: -1,
            },
        };
        let events = ComWrapper::new(Events(std::cell::RefCell::new(Vec::new())));
        let list = events.to_com_ptr::<IEventList>().unwrap();
        let mut context: ProcessContext = std::mem::zeroed();
        // the flags are a c_int on Windows and a c_uint elsewhere
        let (playing, stopped): (u32, u32) = (
            (StatesAndFlags_::kPlaying | StatesAndFlags_::kTempoValid) as _,
            StatesAndFlags_::kTempoValid as _,
        );
        context.sampleRate = case.rate as f64;
        context.tempo = NOTE_BPM;
        context.timeSigNumerator = 4;
        context.timeSigDenominator = 4;
        let mut pos = 0;
        while pos < frames {
            let n = case.len_at(pos);
            context.state = if case.playing(pos) { playing } else { stopped };
            *events.0.borrow_mut() = if case.note_at(pos) {
                vec![note]
            } else {
                Vec::new()
            };
            let mut chans = [l[pos..].as_mut_ptr(), r[pos..].as_mut_ptr()];
            let mut ap = aux.ptrs(pos);
            let stereo = |chans: &mut [*mut f32; 2]| AudioBusBuffers {
                numChannels: 2,
                silenceFlags: 0,
                __field0: AudioBusBuffers__type0 {
                    channelBuffers32: chans.as_mut_ptr(),
                },
            };
            // the Mix, then every aux bus (task-256, task-300)
            let mut out: Vec<AudioBusBuffers> = std::iter::once(stereo(&mut chans))
                .chain(ap.iter_mut().map(stereo))
                .collect();
            context.projectTimeSamples = pos as i64;
            context.continousTimeSamples = pos as i64;
            let mut data = ProcessData {
                processMode: mode,
                symbolicSampleSize: SymbolicSampleSizes_::kSample32 as _,
                numSamples: n as i32,
                numInputs: 0,
                numOutputs: out.len() as i32,
                inputs: null_mut(),
                outputs: out.as_mut_ptr(),
                inputParameterChanges: null_mut(),
                outputParameterChanges: null_mut(),
                inputEvents: list.as_ptr(),
                outputEvents: null_mut(),
                processContext: &mut context,
            };
            assert_eq!(processor.process(&mut data), kResultOk);
            pos += n;
        }
        assert_eq!(processor.setProcessing(0), kResultOk);
        assert_eq!(component.setActive(0), kResultOk);
        assert_eq!(component.terminate(), kResultOk);
    }
    (l, r)
}

#[test]
fn the_vst3_factory_has_the_identity() {
    use vst3::Steinberg::{
        IPluginFactory, IPluginFactory2, IPluginFactory2_iid, PClassInfo2, PFactoryInfo, kResultOk,
    };
    let lib = load();
    let get: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
        unsafe { lib.get(b"GetPluginFactory\0") }.unwrap();
    unsafe {
        let f = get();
        assert!(!f.is_null());
        let vt = &*(*f).vtbl;
        let mut fi: PFactoryInfo = std::mem::zeroed();
        assert_eq!((vt.getFactoryInfo)(f, &mut fi), kResultOk);
        assert_eq!(chars(&fi.vendor), "Reboot");
        assert_eq!(chars(&fi.url), "https://pingw33n.github.io/OpenRB-338/");
        assert!((vt.countClasses)(f) >= 1);
        let mut f2: *mut c_void = null_mut();
        assert_eq!(
            (vt.base.queryInterface)(f as *mut _, &IPluginFactory2_iid, &mut f2),
            kResultOk
        );
        let f2 = f2 as *mut IPluginFactory2;
        let mut ci: PClassInfo2 = std::mem::zeroed();
        assert_eq!(((*(*f2).vtbl).getClassInfo2)(f2, 0, &mut ci), kResultOk);
        let cid: Vec<u8> = ci.cid.iter().map(|&c| c as u8).collect();
        assert_eq!(cid, <OrbPlugin as Vst3Plugin>::PLATFORM_VST3_CLASS_ID);
        // the permanent GUID, as written down once (task-197)
        let guid: Vec<u8> = "EFAB08AFB39D43998A803DC1F84ED3D6"
            .as_bytes()
            .chunks(2)
            .map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap())
            .collect();
        assert_eq!(<OrbPlugin as Vst3Plugin>::VST3_CLASS_ID.to_vec(), guid);
        if !cfg!(windows) {
            assert_eq!(cid, guid);
        }
        assert_eq!(chars(&ci.name), "Reboot Groovebox");
        assert_eq!(chars(&ci.category), "Audio Module Class");
        assert_eq!(chars(&ci.subCategories), "Instrument|Synth");
        assert_eq!(chars(&ci.vendor), "Reboot");
        // the About box's version string, not Cargo's 0.1.0 (task-291). The date and minute are
        // not compared with the About box's: the cdylib and this test binary are built at
        // different times, so their build minutes differ. The shape and the git part are.
        let v = chars(&ci.version);
        let shape = |s: &str| {
            let (n, g) = s.split_once(" (")?;
            let d: Vec<&str> = n.split('.').collect();
            let ok = d.len() == 3 && d.iter().all(|x| x.chars().all(|c| c.is_ascii_digit()));
            (ok && g.ends_with(')')).then(|| g.to_string())
        };
        let about = shape(orb_ui::about::VERSION).expect("the About box string has its shape");
        assert_eq!(shape(&v), Some(about), "{v}");
        ((*(*f2).vtbl).base.base.release)(f2 as *mut _);
        (vt.base.release)(f as *mut _);
    }
}

/// The spec of a parameter by its host name ([`params::name`]).
fn spec_named(name: &str) -> &'static params::Spec {
    let found: Vec<_> = params::SPECS
        .iter()
        .filter(|s| params::name(s.target) == name)
        .collect();
    assert_eq!(found.len(), 1, "{name}");
    found[0]
}

/// The CLAP value of the integer `v` as the released build gave it (its `IntParam`: the f32
/// normalized value times the step count, in f64), and as the new build gives it.
fn clap_value(s: &params::Spec, v: i32) -> f64 {
    let n = (s.max - s.min) as i32;
    ((v - s.min as i32) as f32 / n as f32) as f64 * n as f64
}

/// A state blob being written by the plugin.
unsafe extern "C" fn write(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
    let w = unsafe { &mut *((*s).ctx as *mut Vec<u8>) };
    w.extend_from_slice(unsafe { std::slice::from_raw_parts(buf as *const u8, size as usize) });
    size as i64
}

/// One parameter change event for [`one_event`].
struct OneEvent(clap_event_param_value);

unsafe extern "C" fn one_size(_: *const clap_input_events) -> u32 {
    1
}
unsafe extern "C" fn one_get(l: *const clap_input_events, _: u32) -> *const clap_event_header {
    let e = unsafe { &*((*l).ctx as *const OneEvent) };
    &e.0.header
}

/// task-275: through the CLAP export, the 0..127 values are not stepped and keep the CLAP range
/// 0..127 (the released build's, as stepped `IntParam`s: a host's saved CLAP values and
/// automation keep their meaning; the forked nice-plug's `clap_scale`); every other parameter
/// stays stepped with the range it had. A state in the released build's form (every parameter
/// `{"i32": v}`) restores its values; a fractional host value is shown as its integer, saved
/// as an `f32` and restored.
#[test]
fn the_clap_parameters_are_continuous_and_keep_their_values() {
    use clap_sys::ext::params::{
        CLAP_EXT_PARAMS, CLAP_PARAM_IS_STEPPED, clap_param_info, clap_plugin_params,
    };
    use clap_sys::ext::state::clap_plugin_state;
    let _entry = CLAP_ENTRY.lock().unwrap_or_else(|e| e.into_inner());
    let lib = load();
    let entry: libloading::Symbol<*const clap_plugin_entry> =
        unsafe { lib.get(b"clap_entry\0") }.unwrap();
    let entry = unsafe { &**entry };
    let path = CString::new(library().to_string_lossy().as_bytes()).unwrap();
    // an instance with a song and unusual knob values, saved as the released build saved it
    let song = with_song("full_mix");
    common::set(&song, "d1c3", 101);
    common::set(&song, "d0c7", 3);
    common::set(&song, "d5c1", 7);
    let want: BTreeMap<String, i32> = song.ids().iter().cloned().zip(song.values()).collect();
    unsafe {
        assert!((entry.init.unwrap())(path.as_ptr()));
        let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            as *const clap_plugin_factory;
        let f = &*factory;
        let d = &*(f.get_plugin_descriptor.unwrap())(factory, 0);
        let host_info = clap_host {
            clap_version: CLAP_VERSION,
            host_data: null_mut(),
            name: c"orb-plugin test".as_ptr(),
            vendor: c"OpenRB-338".as_ptr(),
            url: c"".as_ptr(),
            version: c"0".as_ptr(),
            get_extension: Some(host_extension),
            request_restart: Some(host_request),
            request_process: Some(host_request),
            request_callback: Some(host_request),
        };
        let new = || {
            let plugin = (f.create_plugin.unwrap())(factory, &host_info, d.id);
            assert!(!plugin.is_null());
            assert!(((*plugin).init.unwrap())(plugin));
            plugin
        };
        let plugin = new();
        let pl = &*plugin;
        let ext = |plugin: *const clap_plugin, id: &CStr| {
            ((*plugin).get_extension.unwrap())(plugin, id.as_ptr())
        };
        let prm = &*(ext(plugin, CLAP_EXT_PARAMS) as *const clap_plugin_params);
        let st = &*(ext(plugin, CLAP_EXT_STATE) as *const clap_plugin_state);
        let n = (prm.count.unwrap())(plugin);
        assert_eq!(n as usize, params::COUNT);
        // the id (CLAP's) and the spec of each parameter
        let mut by_id = Vec::new();
        let mut continuous = 0;
        for i in 0..n {
            let mut info: clap_param_info = std::mem::zeroed();
            assert!((prm.get_info.unwrap())(plugin, i, &mut info));
            let s = spec_named(&chars(&info.name));
            let stepped = info.flags & CLAP_PARAM_IS_STEPPED != 0;
            assert_eq!(stepped, !s.continuous(), "{}", chars(&info.name));
            assert_eq!(info.min_value, 0.0);
            assert_eq!(
                info.max_value,
                (s.max - s.min) as f64,
                "{}",
                chars(&info.name)
            );
            assert_eq!(info.default_value, clap_value(s, s.default as i32));
            continuous += s.continuous() as usize;
            by_id.push((info.id, s));
        }
        assert_eq!(continuous, 86);
        let id_of = |pid: &str| {
            by_id
                .iter()
                .find(|(_, s)| params::id(s.target) == pid)
                .unwrap()
                .0
        };
        let value = |plugin, cid| {
            let mut v = 0.0;
            assert!((prm.get_value.unwrap())(plugin, cid, &mut v));
            v
        };

        // the released build's state
        let mut reader = Reader {
            data: state_blob(&song),
            pos: 0,
        };
        let stream = clap_istream {
            ctx: &mut reader as *mut Reader as *mut c_void,
            read: Some(read),
        };
        assert!((st.load.unwrap())(plugin, &stream), "the state loads");
        for (cid, s) in &by_id {
            let v = want[&params::id(s.target)];
            assert_eq!(value(plugin, *cid), clap_value(s, v), "{:?}", s.target);
        }

        // a host's value between two integers: shown as the nearest
        let cutoff = id_of("d1c3");
        let event = OneEvent(clap_event_param_value {
            header: clap_event_header {
                size: std::mem::size_of::<clap_event_param_value>() as u32,
                time: 0,
                space_id: CLAP_CORE_EVENT_SPACE_ID,
                type_: CLAP_EVENT_PARAM_VALUE,
                flags: 0,
            },
            param_id: cutoff,
            cookie: null_mut(),
            note_id: -1,
            port_index: -1,
            channel: -1,
            key: -1,
            value: 63.6,
        });
        let in_events = clap_input_events {
            ctx: &event as *const OneEvent as *mut c_void,
            size: Some(one_size),
            get: Some(one_get),
        };
        let out_events = clap_output_events {
            ctx: null_mut(),
            try_push: Some(drop_event),
        };
        (prm.flush.unwrap())(plugin, &in_events, &out_events);
        let got = value(plugin, cutoff);
        assert!((got - 63.6).abs() < 1e-4, "{got}");
        let mut text = [0 as c_char; 64];
        assert!((prm.value_to_text.unwrap())(
            plugin,
            cutoff,
            got,
            text.as_mut_ptr(),
            64
        ));
        assert_eq!(chars(&text), "64");

        // the new build's state: the continuous values as f32, the rest as i32; it restores
        let mut saved = Vec::<u8>::new();
        let out = clap_ostream {
            ctx: &mut saved as *mut Vec<u8> as *mut c_void,
            write: Some(write),
        };
        assert!((st.save.unwrap())(plugin, &out));
        let json: serde_json::Value = serde_json::from_slice(&saved[8..]).unwrap();
        for s in &params::SPECS {
            let v = &json["params"][params::id(s.target)];
            let key = if s.continuous() { "f32" } else { "i32" };
            assert!(v.get(key).is_some(), "{}: {v}", params::id(s.target));
        }
        let fresh = new();
        let mut reader = Reader {
            data: saved,
            pos: 0,
        };
        let stream = clap_istream {
            ctx: &mut reader as *mut Reader as *mut c_void,
            read: Some(read),
        };
        let st2 = &*(ext(fresh, CLAP_EXT_STATE) as *const clap_plugin_state);
        assert!((st2.load.unwrap())(fresh, &stream));
        for (cid, s) in &by_id {
            assert_eq!(value(fresh, *cid), value(plugin, *cid), "{:?}", s.target);
        }
        (pl.destroy.unwrap())(plugin);
        ((*fresh).destroy.unwrap())(fresh);
        (entry.deinit.unwrap())();
    }
}

/// task-275: through the VST3 export, the 0..127 values have no step count and every other
/// parameter its range's; the normalized value of every integer is `(v - min) / (max - min)`,
/// as the released build's.
#[test]
fn the_vst3_parameters_are_continuous() {
    use vst3::ComPtr;
    use vst3::Steinberg::Vst::{IComponent, IEditController, IEditControllerTrait, ParameterInfo};
    use vst3::Steinberg::{IPluginBaseTrait, IPluginFactory, kResultOk};
    let lib = load();
    let get: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
        unsafe { lib.get(b"GetPluginFactory\0") }.unwrap();
    unsafe {
        let f = get();
        let vt = &*(*f).vtbl;
        let mut ci: vst3::Steinberg::PClassInfo = std::mem::zeroed();
        assert_eq!((vt.getClassInfo)(f, 0, &mut ci), kResultOk);
        let obj = create_instance(f, &ci.cid, &vst3::Steinberg::Vst::IComponent_iid);
        let component = ComPtr::<IComponent>::from_raw(obj as *mut IComponent).unwrap();
        assert_eq!(component.initialize(null_mut()), kResultOk);
        let ctl = component.cast::<IEditController>().unwrap();
        let mut continuous = 0;
        let mut seen = 0;
        for i in 0..ctl.getParameterCount() {
            let mut info: ParameterInfo = std::mem::zeroed();
            assert_eq!(ctl.getParameterInfo(i, &mut info), kResultOk);
            let n = info.title.iter().position(|&c| c == 0).unwrap();
            let title = String::from_utf16(&info.title[..n]).unwrap();
            // nice-plug's hidden MIDI CC parameters
            let Some(s) = params::SPECS
                .iter()
                .find(|s| params::name(s.target) == title)
            else {
                continue;
            };
            seen += 1;
            let want = if s.continuous() {
                0
            } else {
                (s.max - s.min) as i32
            };
            assert_eq!(info.stepCount, want, "{title}");
            continuous += s.continuous() as usize;
            for v in s.min..=s.max {
                let got = ctl.plainParamToNormalized(info.id, v as f64);
                let old = (v - s.min) as f32 / (s.max - s.min) as f32;
                assert_eq!(got, old as f64, "{title} {v}");
            }
        }
        assert_eq!((seen, continuous), (params::COUNT, 86));
        assert_eq!(component.terminate(), kResultOk);
        drop(ctl);
        drop(component);
        (vt.base.release)(f as *mut _);
    }
}

/// task-351: the bundle's factory has the instrument first (its class id unchanged) and the
/// four effect plugins after it, each with its own class id, the Fx category, one stereo input
/// and one stereo output, its parameters; through the VST3 calls of an offline render an
/// impulse comes out of each as out of its process side in-process (`FxCore`).
#[test]
fn the_effect_plugins_are_classes_of_the_bundle() {
    use orb_plugin::fx::{self, CompKind, DelayKind, DistKind, Effect, FxKind, PcfKind};
    use vst3::ComPtr;
    use vst3::Steinberg::Vst::{
        AudioBusBuffers, AudioBusBuffers__type0, BusDirections_, IAudioProcessor,
        IAudioProcessorTrait, IComponent, IComponentTrait, IEditController, IEditControllerTrait,
        MediaTypes_, ParameterInfo, ProcessContext, ProcessContext_::StatesAndFlags_, ProcessData,
        ProcessModes_, ProcessSetup, SymbolicSampleSizes_,
    };
    use vst3::Steinberg::{
        IPluginBaseTrait, IPluginFactory, IPluginFactory2, IPluginFactory2_iid, PClassInfo2,
        kResultOk,
    };
    let classes: [(Effect, [u8; 16], &str, &str); 4] = [
        (
            Effect::Pcf,
            PcfKind::CLASS_ID,
            "238D10FE0A194FC59BDE6FECB058E8A4",
            "Fx|Filter",
        ),
        (
            Effect::Distortion,
            DistKind::CLASS_ID,
            "B74DC5A5C4F04F268EC11FDB752D3AD6",
            "Fx|Distortion",
        ),
        (
            Effect::Delay,
            DelayKind::CLASS_ID,
            "B5B482F7A4B14F4E956179A3C095B9BB",
            "Fx|Delay",
        ),
        (
            Effect::Compressor,
            CompKind::CLASS_ID,
            "5FE1B0478B7842269551C07EC4712353",
            "Fx|Dynamics",
        ),
    ];
    let hex = |s: &str| -> Vec<u8> {
        s.as_bytes()
            .chunks(2)
            .map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap())
            .collect()
    };
    let lib = load();
    let get: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
        unsafe { lib.get(b"GetPluginFactory\0") }.unwrap();
    unsafe {
        let f = get();
        let vt = &*(*f).vtbl;
        assert_eq!((vt.countClasses)(f), 5);
        let mut f2: *mut c_void = null_mut();
        assert_eq!(
            (vt.base.queryInterface)(f as *mut _, &IPluginFactory2_iid, &mut f2),
            kResultOk
        );
        let f2 = f2 as *mut IPluginFactory2;
        let mut ci: PClassInfo2 = std::mem::zeroed();
        assert_eq!(((*(*f2).vtbl).getClassInfo2)(f2, 0, &mut ci), kResultOk);
        assert_eq!(
            chars(&ci.name),
            "Reboot Groovebox",
            "the instrument is the first class"
        );
        for (i, (e, id, guid, sub)) in classes.into_iter().enumerate() {
            assert_eq!(id.to_vec(), hex(guid), "{e:?}");
            let mut ci: PClassInfo2 = std::mem::zeroed();
            assert_eq!(
                ((*(*f2).vtbl).getClassInfo2)(f2, i as i32 + 1, &mut ci),
                kResultOk
            );
            if !cfg!(windows) {
                let cid: Vec<u8> = ci.cid.iter().map(|&c| c as u8).collect();
                assert_eq!(cid, id.to_vec(), "{e:?}");
            }
            assert_eq!(chars(&ci.name), e.name());
            assert_eq!(chars(&ci.category), "Audio Module Class");
            assert_eq!(chars(&ci.subCategories), sub);
            assert_eq!(chars(&ci.vendor), "Reboot");

            let obj = create_instance(f, &ci.cid, &vst3::Steinberg::Vst::IComponent_iid);
            let component = ComPtr::<IComponent>::from_raw(obj as *mut IComponent).unwrap();
            assert_eq!(component.initialize(null_mut()), kResultOk);
            let audio: vst3::Steinberg::Vst::MediaType = MediaTypes_::kAudio as _;
            let input: vst3::Steinberg::Vst::BusDirection = BusDirections_::kInput as _;
            let output: vst3::Steinberg::Vst::BusDirection = BusDirections_::kOutput as _;
            assert_eq!(component.getBusCount(audio, input), 1, "{e:?}");
            assert_eq!(component.getBusCount(audio, output), 1, "{e:?}");
            // the parameters, by title (nice-plug adds no MIDI CC parameters without MIDI)
            let ctl = component.cast::<IEditController>().unwrap();
            let mut titles = Vec::new();
            for k in 0..ctl.getParameterCount() {
                let mut info: ParameterInfo = std::mem::zeroed();
                assert_eq!(ctl.getParameterInfo(k, &mut info), kResultOk);
                let n = info.title.iter().position(|&c| c == 0).unwrap();
                titles.push(String::from_utf16(&info.title[..n]).unwrap());
            }
            let want: Vec<String> = e.params().iter().map(|p| e.param_name(p)).collect();
            assert_eq!(titles, want, "{e:?}");

            // an offline render of an impulse, the host rolling at 120 BPM
            let processor = component.cast::<IAudioProcessor>().unwrap();
            let frames = 44_100;
            let buf = 512;
            let mode: i32 = ProcessModes_::kOffline as _;
            let mut setup = ProcessSetup {
                processMode: mode,
                symbolicSampleSize: SymbolicSampleSizes_::kSample32 as _,
                maxSamplesPerBlock: buf as i32,
                sampleRate: 44_100.0,
            };
            assert_eq!(processor.setupProcessing(&mut setup), kResultOk);
            assert_eq!(component.setActive(1), kResultOk);
            assert_eq!(processor.setProcessing(1), kResultOk);
            let mut x = vec![0f32; frames];
            for k in (100..frames).step_by(5000) {
                x[k] = 0.8;
            }
            let (mut il, mut ir) = (x.clone(), x.clone());
            let (mut ol, mut or) = (vec![0f32; frames], vec![0f32; frames]);
            let mut context: ProcessContext = std::mem::zeroed();
            let flags: u32 = (StatesAndFlags_::kPlaying
                | StatesAndFlags_::kTempoValid
                | StatesAndFlags_::kProjectTimeMusicValid) as _;
            context.state = flags as _;
            context.sampleRate = 44_100.0;
            context.tempo = 120.0;
            context.timeSigNumerator = 4;
            context.timeSigDenominator = 4;
            let mut pos = 0;
            while pos < frames {
                let n = buf.min(frames - pos);
                context.projectTimeSamples = pos as i64;
                context.projectTimeMusic = pos as f64 * 2.0 / 44_100.0;
                let mut ins = [il[pos..].as_mut_ptr(), ir[pos..].as_mut_ptr()];
                let mut outs = [ol[pos..].as_mut_ptr(), or[pos..].as_mut_ptr()];
                let stereo = |chans: &mut [*mut f32; 2]| AudioBusBuffers {
                    numChannels: 2,
                    silenceFlags: 0,
                    __field0: AudioBusBuffers__type0 {
                        channelBuffers32: chans.as_mut_ptr(),
                    },
                };
                let mut inb = [stereo(&mut ins)];
                let mut outb = [stereo(&mut outs)];
                let mut data = ProcessData {
                    processMode: mode,
                    symbolicSampleSize: SymbolicSampleSizes_::kSample32 as _,
                    numSamples: n as i32,
                    numInputs: 1,
                    numOutputs: 1,
                    inputs: inb.as_mut_ptr(),
                    outputs: outb.as_mut_ptr(),
                    inputParameterChanges: null_mut(),
                    outputParameterChanges: null_mut(),
                    inputEvents: null_mut(),
                    outputEvents: null_mut(),
                    processContext: &mut context,
                };
                assert_eq!(processor.process(&mut data), kResultOk);
                pos += n;
            }
            assert_eq!(processor.setProcessing(0), kResultOk);
            assert_eq!(component.setActive(0), kResultOk);
            // the in-process reference, with the defaults
            let p = fx::FxParams::new(e);
            let mut core = fx::FxCore::new(e, 44_100, &p.values(), p.shared.clone());
            let (mut wl, mut wr) = (x.clone(), x.clone());
            let mut pos = 0;
            while pos < frames {
                let n = buf.min(frames - pos);
                let t = orb_plugin::core::HostTransport {
                    playing: true,
                    tempo: Some(120.0),
                    pos_beats: Some(pos as f64 * 2.0 / 44_100.0),
                };
                core.process(
                    &mut wl[pos..pos + n],
                    &mut wr[pos..pos + n],
                    &p.values(),
                    &t,
                );
                pos += n;
            }
            assert!(common::peak(&ol) > 0.01, "{e:?}: the impulses come out");
            assert_eq!(ol, wl, "{e:?}: left");
            assert_eq!(or, wr, "{e:?}: right");
            assert_eq!(component.terminate(), kResultOk);
            drop(processor);
            drop(ctl);
            drop(component);
        }
        ((*(*f2).vtbl).base.base.release)(f2 as *mut _);
        (vt.base.release)(f as *mut _);
    }
}
