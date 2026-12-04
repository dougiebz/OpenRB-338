//! This fork's CLAP exports of the task-351 effect plugins: the plugin library's CLAP factory holds
//! the instrument and the four effect plugins, each with its identity and its parameters, and an
//! effect plugin's state round-trips: values set through the host's parameter events are saved,
//! loaded into a new instance, and saved again to the same bytes.
//!
//! The test builds the library and loads it as a host does (as `tests/exports.rs`).

mod common;

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::{
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_PARAM_VALUE, clap_event_header, clap_event_param_value,
    clap_input_events, clap_output_events,
};
use clap_sys::ext::audio_ports::{
    CLAP_EXT_AUDIO_PORTS, clap_audio_port_info, clap_plugin_audio_ports,
};
use clap_sys::ext::params::{CLAP_EXT_PARAMS, clap_param_info, clap_plugin_params};
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_plugin_state};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::id::clap_id;
use clap_sys::plugin::clap_plugin;
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use orb_plugin::fx::Effect;

/// The effect plugins in the order the library exports them, after the instrument.
const EFFECTS: [Effect; 4] = [
    Effect::Pcf,
    Effect::Distortion,
    Effect::Delay,
    Effect::Compressor,
];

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

/// The parameter events one flush takes.
struct Events(Vec<clap_event_param_value>);

unsafe extern "C" fn events_size(l: *const clap_input_events) -> u32 {
    let e = unsafe { &*((*l).ctx as *const Events) };
    e.0.len() as u32
}
unsafe extern "C" fn events_get(l: *const clap_input_events, i: u32) -> *const clap_event_header {
    let e = unsafe { &*((*l).ctx as *const Events) };
    &e.0[i as usize].header
}
unsafe extern "C" fn drop_event(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

unsafe extern "C" fn write(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
    let v = unsafe { &mut *((*s).ctx as *mut Vec<u8>) };
    v.extend_from_slice(unsafe { std::slice::from_raw_parts(buf as *const u8, size as usize) });
    size as i64
}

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

unsafe fn ext(plugin: *const clap_plugin, id: &CStr) -> *const c_void {
    unsafe { ((*plugin).get_extension.unwrap())(plugin, id.as_ptr()) }
}

unsafe fn save(plugin: *const clap_plugin) -> Vec<u8> {
    let st = unsafe { &*(ext(plugin, CLAP_EXT_STATE) as *const clap_plugin_state) };
    let mut out = Vec::new();
    let stream = clap_ostream {
        ctx: &mut out as *mut Vec<u8> as *mut c_void,
        write: Some(write),
    };
    assert!(unsafe { (st.save.unwrap())(plugin, &stream) });
    out
}

#[test]
fn the_clap_factory_has_the_five_plugins_and_the_effects_states_round_trip() {
    let lib = unsafe { libloading::Library::new(library()) }.expect("the plugin library loads");
    let entry: libloading::Symbol<*const clap_plugin_entry> =
        unsafe { lib.get(b"clap_entry\0") }.unwrap();
    let entry = unsafe { &**entry };
    let path = CString::new(library().to_string_lossy().as_bytes()).unwrap();
    unsafe {
        assert!((entry.init.unwrap())(path.as_ptr()));
        let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
            as *const clap_plugin_factory;
        let f = &*factory;
        assert_eq!((f.get_plugin_count.unwrap())(factory), 5);
        let d0 = &*(f.get_plugin_descriptor.unwrap())(factory, 0);
        assert_eq!(text(d0.id), orb_plugin::CLAP_ID);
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
        for (k, e) in EFFECTS.into_iter().enumerate() {
            let d = &*(f.get_plugin_descriptor.unwrap())(factory, 1 + k as u32);
            assert_eq!(text(d.id), e.clap_id());
            assert_eq!(text(d.name), e.name());
            let mut features = Vec::new();
            let mut fp = d.features;
            while !(*fp).is_null() {
                features.push(text(*fp));
                fp = fp.add(1);
            }
            assert_eq!(features[0], "audio-effect", "{e:?}");

            let new = || {
                let plugin = (f.create_plugin.unwrap())(factory, &host_info, d.id);
                assert!(!plugin.is_null());
                assert!(((*plugin).init.unwrap())(plugin));
                plugin
            };
            let plugin = new();
            // a stereo input and a stereo output
            let ports = &*(ext(plugin, CLAP_EXT_AUDIO_PORTS) as *const clap_plugin_audio_ports);
            for is_input in [true, false] {
                assert_eq!((ports.count.unwrap())(plugin, is_input), 1);
                let mut info: clap_audio_port_info = std::mem::zeroed();
                assert!((ports.get.unwrap())(plugin, 0, is_input, &mut info));
                assert_eq!(info.channel_count, 2);
            }
            let prm = &*(ext(plugin, CLAP_EXT_PARAMS) as *const clap_plugin_params);
            let n = (prm.count.unwrap())(plugin);
            assert_eq!(n as usize, e.params().len(), "{e:?}");
            // every parameter to a value other than its default, through the host's events
            let mut infos = Vec::new();
            let mut events = Events(Vec::new());
            for i in 0..n {
                let mut info: clap_param_info = std::mem::zeroed();
                assert!((prm.get_info.unwrap())(plugin, i, &mut info));
                assert!(
                    chars(&info.name).starts_with(device_word(e)),
                    "{}",
                    chars(&info.name)
                );
                let v = if info.default_value == info.max_value {
                    info.min_value
                } else {
                    info.max_value
                };
                events.0.push(clap_event_param_value {
                    header: clap_event_header {
                        size: size_of::<clap_event_param_value>() as u32,
                        time: 0,
                        space_id: CLAP_CORE_EVENT_SPACE_ID,
                        type_: CLAP_EVENT_PARAM_VALUE,
                        flags: 0,
                    },
                    param_id: info.id,
                    cookie: null_mut(),
                    note_id: -1,
                    port_index: -1,
                    channel: -1,
                    key: -1,
                    value: v,
                });
                infos.push((info.id, v));
            }
            let input = clap_input_events {
                ctx: &events as *const Events as *mut c_void,
                size: Some(events_size),
                get: Some(events_get),
            };
            let output = clap_output_events {
                ctx: null_mut(),
                try_push: Some(drop_event),
            };
            (prm.flush.unwrap())(plugin, &input, &output);
            let value = |plugin: *const clap_plugin, id: clap_id| {
                let mut v = 0.0;
                assert!((prm.get_value.unwrap())(plugin, id, &mut v));
                v
            };
            for &(id, v) in &infos {
                assert_eq!(value(plugin, id), v, "{e:?} set");
            }
            let saved = save(plugin);

            // a new instance takes the state
            let other = new();
            let st = &*(ext(other, CLAP_EXT_STATE) as *const clap_plugin_state);
            let mut reader = Reader {
                data: saved.clone(),
                pos: 0,
            };
            let stream = clap_istream {
                ctx: &mut reader as *mut Reader as *mut c_void,
                read: Some(read),
            };
            assert!((st.load.unwrap())(other, &stream), "{e:?}: the state loads");
            for &(id, v) in &infos {
                assert_eq!(value(other, id), v, "{e:?} restored");
            }
            assert_eq!(
                save(other),
                saved,
                "{e:?}: the restored state saves the same"
            );
            for p in [plugin, other] {
                ((*p).destroy.unwrap())(p);
            }
        }
        (entry.deinit.unwrap())();
    }
}

/// The first word of an effect's parameter names.
fn device_word(e: Effect) -> &'static str {
    match e {
        Effect::Pcf => "PCF",
        Effect::Delay => "Delay",
        Effect::Distortion => "Distortion",
        Effect::Compressor => "Compressor",
    }
}
