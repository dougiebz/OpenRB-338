//! task-332 (this fork's addition): the MIDI output of the notes the plugin's sequencers play.
//! Its notes equal the drag-out clip of each pattern at the frames where the engine plays them
//! (criterion 1); no note hangs (criterion 2); notes played in note mode are not sent
//! (criterion 3).

mod common;

use std::collections::BTreeSet;

use common::{activate, set};
use nice_plug::prelude::Params;
use orb_engine::seq::{TEMPO_STEP, trunc};
use orb_engine::song::Device;
use orb_player::Command;
use orb_player::midi::Message;
use orb_plugin::clip;
use orb_plugin::core::{Core, HostEvent, HostTransport};
use orb_plugin::editor::clip_controls;
use orb_plugin::instance::{Mode, OrbParams};
use orb_plugin::midi_out::OutNote;

/// The patterns' steps.
const STEPS: u8 = 8;
/// The host's tempo: below 215 BPM a block advances the song's tick by less than one, so every
/// tick has a block.
const BPM: f64 = 150.0;

/// A 303 pattern of [`STEPS`] steps (six bytes each), with the Shuffle flag `shuffle`.
fn pattern_303(shuffle: bool, steps: &[[u8; 6]]) -> Box<[u8]> {
    let mut b = vec![0u8; clip::LEN_303];
    b[0] = shuffle as u8;
    b[1] = STEPS;
    for (k, s) in steps.iter().enumerate() {
        b[2 + 6 * k..8 + 6 * k].copy_from_slice(s);
    }
    b.into()
}

/// A drum pattern of [`STEPS`] steps (AC and 11 instruments each).
fn pattern_drums(shuffle: bool, steps: &[[u8; 12]]) -> Box<[u8]> {
    let mut b = vec![0u8; clip::LEN_DRUM];
    b[0] = shuffle as u8;
    b[1] = STEPS;
    for (k, s) in steps.iter().enumerate() {
        b[2 + 12 * k..14 + 12 * k].copy_from_slice(s);
    }
    b.into()
}

/// The first 303's pattern: an accent, a slide to another key, a slide into a tie, a rest, Up,
/// Down, a rest after a slide (the pitch moves, legato); the last step does not slide.
fn bass_1() -> [[u8; 6]; 8] {
    [
        [0, 0, 1, 0, 0, 0],
        [3, 1, 0, 0, 0, 0],
        [7, 1, 0, 0, 0, 0],
        [7, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 1],
        [5, 0, 1, 1, 0, 0],
        [10, 1, 0, 0, 1, 0],
        [10, 0, 1, 0, 0, 1],
    ]
}

/// The second 303's: two tied slides, accents; played with Shuffle.
fn bass_2() -> [[u8; 6]; 8] {
    [
        [12, 1, 1, 0, 0, 0],
        [12, 1, 0, 0, 0, 0],
        [12, 0, 0, 0, 0, 0],
        [2, 0, 0, 0, 0, 0],
        [4, 1, 1, 0, 0, 0],
        [9, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 1],
        [11, 0, 1, 0, 1, 0],
    ]
}

/// The 808's: every instrument, accents; played with Shuffle.
fn drums_808() -> [[u8; 12]; 8] {
    [
        [1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1],
        [0, 0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1],
        [0, 1, 0, 0, 1, 0, 1, 0, 0, 0, 1, 0],
        [1, 0, 1, 0, 0, 1, 0, 1, 1, 0, 0, 1],
        [0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0],
        [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0],
    ]
}

/// The 909's: the values 1..4 (flams 3 and 4) and a flam-only 5, accents.
fn drums_909() -> [[u8; 12]; 8] {
    [
        [0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0],
        [1, 0, 2, 0, 0, 0, 0, 0, 2, 0, 0, 0],
        [0, 3, 0, 4, 0, 0, 0, 0, 1, 0, 0, 0],
        [1, 0, 4, 0, 3, 5, 0, 0, 0, 1, 0, 0],
        [0, 2, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0],
        [0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 1, 0],
        [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
    ]
}

/// The four sections' pattern 0 (and, for the 303s, `extra` as pattern 1), Latch Pattern
/// Mode.
fn instance(patterns: [Box<[u8]>; 4], extra: Option<Box<[u8]>>) -> OrbParams {
    let p = OrbParams::new();
    p.set_mode(Mode::Latch);
    let devices = [
        Device::Tb303_1,
        Device::Tb303_2,
        Device::Tr808,
        Device::Tr909,
    ];
    for (device, bytes) in devices.into_iter().zip(patterns) {
        p.edit(Command::Pattern {
            device,
            pattern: 0,
            bytes,
        })
        .unwrap();
    }
    if let Some(bytes) = extra {
        p.edit(Command::Pattern {
            device: Device::Tb303_1,
            pattern: 1,
            bytes,
        })
        .unwrap();
    }
    p
}

fn clip_instance() -> (OrbParams, [Vec<u8>; 4]) {
    let pats: [Box<[u8]>; 4] = [
        pattern_303(false, &bass_1()),
        pattern_303(true, &bass_2()),
        pattern_drums(true, &drums_808()),
        pattern_drums(false, &drums_909()),
    ];
    let bytes = pats.clone().map(|b| b.to_vec());
    (instance(pats, None), bytes)
}

/// A note at an absolute host frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct At {
    frame: u64,
    channel: u8,
    key: u8,
    velocity: u8,
}

/// Runs calls of `buf` frames up to `frames`; before each call `before(start, p, core)` may
/// change the parameters or the instance and gives the call's transport and MIDI input.
fn run(
    p: &OrbParams,
    core: &mut Core,
    frames: u64,
    buf: usize,
    mut before: impl FnMut(u64, &OrbParams, &mut Core) -> (HostTransport, Vec<HostEvent>),
) -> Vec<At> {
    let mut out = Vec::new();
    let mut start = 0u64;
    while start < frames {
        let n = (buf as u64).min(frames - start) as usize;
        let (t, ev) = before(start, p, core);
        let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
        core.process_with(&mut l, &mut r, &p.values(), &t, &ev);
        let mut last = 0;
        core.midi_out(|e: OutNote| {
            assert!((e.frame as usize) < n, "in the call");
            assert!(e.frame >= last, "in order");
            last = e.frame;
            out.push(At {
                frame: start + e.frame as u64,
                channel: e.channel,
                key: e.key,
                velocity: e.velocity,
            });
        });
        start += n as u64;
    }
    out
}

/// The host plays at [`BPM`] without a position (the song runs free from its start).
fn free(_: u64, _: &OrbParams, _: &mut Core) -> (HostTransport, Vec<HostEvent>) {
    (
        HostTransport {
            playing: true,
            tempo: Some(BPM),
            pos_beats: None,
        },
        Vec::new(),
    )
}

/// The engine's tick after each block, as its clock computes it (`Sequencer::tick`): the song
/// is played at the first block (the plugin's sync) and the position grows by the tempo's step.
fn ticks(blocks: usize) -> Vec<i32> {
    let inc = (BPM * 1000.0).round() as u32 as i32 as f64 * TEMPO_STEP;
    let mut pos = 0.0f64;
    (0..blocks)
        .map(|_| {
            pos += inc;
            trunc(pos)
        })
        .collect()
}

/// The host frame where engine block `m` plays: `ceil((64m + D) * rate / 44100)`, `D` 64 at
/// 44.1 kHz, 64 + the resampler kernel's half width 32 above.
fn host_frame(m: usize, rate: u32) -> u64 {
    let d = if rate == 44_100 { 64 } else { 96 };
    ((64 * m as u64 + d) * rate as u64).div_ceil(44_100)
}

#[test]
fn the_notes_are_the_drag_out_clips_as_the_engine_plays_them() {
    let len = STEPS as i32 * 48;
    // the first loop is left out: a start does not step at its first tick (the original's
    // clock), so the first step and its gate come a tick late
    let loops = 1..4;
    for rate in [44_100u32, 48_000] {
        for buf in [97usize, 333] {
            let (p, bytes) = clip_instance();
            let controls = clip_controls(&p.values());
            let mut core = activate(&p, rate);
            let ticks = ticks(20_000);
            let block_of = |t: i32| ticks.iter().position(|&x| x >= t.max(1)).unwrap();
            let frame_of = |t: i32| host_frame(block_of(t), rate);
            let frames = frame_of(len * loops.end) + 4096;
            let got = run(&p, &mut core, frames, buf, free);
            let (lo, hi) = (frame_of(len * loops.start), frame_of(len * loops.end));
            let mut got: Vec<At> = got
                .into_iter()
                .filter(|a| (lo..hi).contains(&a.frame))
                .collect();
            let mut want = Vec::new();
            for l in loops.clone() {
                for (c, b) in bytes.iter().enumerate() {
                    for n in clip::notes(c, b, &controls) {
                        let base = l * len;
                        want.push(At {
                            frame: frame_of(base + n.start as i32),
                            channel: c as u8,
                            key: n.key,
                            velocity: n.velocity,
                        });
                        want.push(At {
                            frame: frame_of(base + n.end as i32),
                            channel: c as u8,
                            key: n.key,
                            velocity: 0,
                        });
                    }
                }
            }
            let key = |a: &At| (a.channel, a.key, a.frame, a.velocity);
            got.sort_by_key(key);
            want.sort_by_key(key);
            assert!(want.len() > 150, "the patterns have notes: {}", want.len());
            assert_eq!(got.len(), want.len(), "rate {rate}, buffer {buf}");
            for (g, w) in got.iter().zip(&want) {
                assert!(
                    g.channel == w.channel
                        && g.key == w.key
                        && g.velocity == w.velocity
                        && g.frame.abs_diff(w.frame) <= 1,
                    "rate {rate}, buffer {buf}: got {g:?}, want {w:?}"
                );
            }
            // the shuffled sections are shuffled (the test covers it)
            assert!(controls.shuffle > 0);
        }
    }
}

/// The notes on at the start of frame `f`.
fn sounding(ev: &[At], f: u64) -> BTreeSet<(u8, u8)> {
    let mut s = BTreeSet::new();
    for e in ev.iter().filter(|e| e.frame < f) {
        if e.velocity > 0 {
            s.insert((e.channel, e.key));
        } else {
            s.remove(&(e.channel, e.key));
        }
    }
    s
}

/// Each note in `notes` gets a note-off in `[from, to)`.
fn ended(ev: &[At], notes: &BTreeSet<(u8, u8)>, from: u64, to: u64, what: &str) {
    for &(c, k) in notes {
        assert!(
            ev.iter().any(|e| e.channel == c
                && e.key == k
                && e.velocity == 0
                && (from..to).contains(&e.frame)),
            "{what}: no note-off for channel {c} key {k} in {from}..{to}"
        );
    }
}

/// A 303 pattern that always slides (its gate never closes) and the clip test's others, so a
/// 303 note is always sounding.
fn hold_instance() -> OrbParams {
    let held: Vec<[u8; 6]> = (0..8).map(|k| [k * 2, 1, 0, 0, 0, 0]).collect();
    let other: Vec<[u8; 6]> = (0..8).map(|k| [20 - k, 1, 1, 0, 0, 0]).collect();
    instance(
        [
            pattern_303(false, &held),
            pattern_303(true, &bass_2()),
            pattern_drums(true, &drums_808()),
            pattern_drums(false, &drums_909()),
        ],
        Some(pattern_303(false, &other)),
    )
}

/// The host plays at [`BPM`] with its position from frame 0.
fn positioned(start: u64, rate: u32) -> HostTransport {
    HostTransport {
        playing: true,
        tempo: Some(BPM),
        pos_beats: Some(start as f64 * BPM / 60.0 / rate as f64),
    }
}

/// The frame of the event in the no-hang tests, and how long after it the note-offs may come
/// (the blocks rendered ahead and the latency).
const EVENT: u64 = 40_000;
const SLACK: u64 = 4 * 64 + 120;

#[test]
fn no_note_hangs_on_stop_jump_mute_pattern_change_state_load_or_deactivate() {
    for rate in [44_100u32, 48_000] {
        for case in ["stop", "jump", "mute", "pattern", "state", "deactivate"] {
            let p = hold_instance();
            let saved: Vec<(String, i32)> = p.ids().iter().cloned().zip(p.values()).collect();
            let fields = p.serialize_fields();
            let mut core = activate(&p, rate);
            let frames = EVENT + 20_000;
            let mut released = Vec::new();
            let ev = run(&p, &mut core, frames, 101, |start, p, core| {
                let at_event = (start..start + 101).contains(&EVENT) && start != EVENT;
                let after = start >= EVENT;
                let mut t = positioned(start, rate);
                let mut input = Vec::new();
                match case {
                    "stop" if after => t.playing = false,
                    "jump" if after => t = positioned(start - EVENT, rate),
                    "mute" if at_event => set(p, "d0c5", 0),
                    "pattern" if at_event => input.push(HostEvent {
                        frame: (EVENT - start) as u32,
                        message: Message::NoteOn {
                            channel: 0,
                            note: 1,
                            velocity: 100,
                        },
                    }),
                    "state" if at_event => {
                        for (id, v) in &saved {
                            set(p, id, *v);
                        }
                        p.deserialize_fields(&fields);
                    }
                    "deactivate" if at_event => {
                        core.release_all(|n| released.push(n));
                    }
                    _ => {}
                }
                (t, input)
            });
            // the call that holds the event's frame starts here
            let call = EVENT / 101 * 101;
            let (from, at) = match case {
                "stop" | "jump" => (EVENT, EVENT),
                _ => (call, call + 101),
            };
            let before = sounding(&ev, from);
            assert!(
                before.iter().any(|&(c, _)| c == 0),
                "{case} at {rate}: a 303 note sounds: {before:?}"
            );
            match case {
                "deactivate" => {
                    let off: BTreeSet<(u8, u8)> = released
                        .iter()
                        .inspect(|n| assert_eq!((n.velocity, n.frame), (0, 0)))
                        .map(|n| (n.channel, n.key))
                        .collect();
                    // the host received these and their offs had not come yet
                    assert_eq!(off, sounding(&ev, call), "deactivate at {rate}");
                    assert!(off.iter().any(|&(c, _)| c == 0));
                }
                "mute" => {
                    let s0 = before.iter().filter(|n| n.0 == 0).copied().collect();
                    ended(&ev, &s0, from, at + SLACK, "mute");
                    assert!(
                        !ev.iter()
                            .any(|e| e.channel == 0 && e.velocity > 0 && e.frame >= at + SLACK),
                        "mute at {rate}: a muted section sends nothing"
                    );
                }
                "pattern" => {
                    let s0 = before.iter().filter(|n| n.0 == 0).copied().collect();
                    ended(&ev, &s0, from, at + SLACK, "pattern change");
                }
                _ => ended(&ev, &before, from, at + SLACK, case),
            }
            if case == "stop" {
                assert!(
                    sounding(&ev, frames).is_empty(),
                    "stop: nothing sounds after"
                );
                assert!(
                    !ev.iter()
                        .any(|e| e.velocity > 0 && e.frame >= EVENT + SLACK)
                );
            }
        }
    }
}

#[test]
fn notes_played_in_note_mode_are_not_sent() {
    // note mode (the default) with the host playing: the notes sound, nothing is sent
    let p = OrbParams::new();
    let mut core = activate(&p, 44_100);
    let ev = run(&p, &mut core, 30_000, 256, |start, _, _| {
        let mut input = Vec::new();
        if start % 2048 == 0 {
            for channel in 0..4 {
                let note = if channel < 2 { 48 } else { 36 };
                input.push(HostEvent {
                    frame: 0,
                    message: Message::NoteOn {
                        channel,
                        note,
                        velocity: 100,
                    },
                });
                input.push(HostEvent {
                    frame: 200,
                    message: Message::NoteOff {
                        channel,
                        note,
                        velocity: 0,
                    },
                });
            }
        }
        (positioned(start, 44_100), input)
    });
    assert!(
        ev.is_empty(),
        "nothing echoed: {:?}",
        &ev[..ev.len().min(4)]
    );
}

#[test]
fn a_muted_section_sends_nothing() {
    let (p, _) = clip_instance();
    set(&p, "d0c17", 0);
    let mut core = activate(&p, 44_100);
    let ev = run(&p, &mut core, 60_000, 128, free);
    assert!(!ev.iter().any(|e| e.channel == 2), "the 808 is muted");
    for c in [0, 1, 3] {
        assert!(ev.iter().any(|e| e.channel == c), "channel {c} sends");
    }
}
