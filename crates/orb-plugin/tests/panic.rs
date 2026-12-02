//! This fork's Panic in the plugin (`OrbParams::panic`, the editor's menu bar button): the
//! process side, at its next block, lets go of note mode's held notes, stops every sound and
//! sends a note-off for every note of its MIDI output that is on; the transport, the mode and
//! the parameters stay as they were, and a playing song's next notes go out as before.

mod common;

use std::collections::BTreeSet;

use common::{activate, peak};
use orb_engine::song::Device;
use orb_player::Command;
use orb_player::midi::Message;
use orb_plugin::clip;
use orb_plugin::core::{Core, HostEvent, HostTransport};
use orb_plugin::instance::{Mode, OrbParams};
use orb_plugin::midi_out::OutNote;

/// The loudest output after a Panic: one int16 step (the output is int16 over 32768).
const QUIET: f32 = 1.0 / 32768.0;

const STOPPED: HostTransport = HostTransport {
    playing: false,
    tempo: None,
    pos_beats: None,
};

fn on(frame: u32, channel: u8, note: u8) -> HostEvent {
    HostEvent {
        frame,
        message: Message::NoteOn {
            channel,
            note,
            velocity: 110,
        },
    }
}

fn off(frame: u32, channel: u8, note: u8) -> HostEvent {
    HostEvent {
        frame,
        message: Message::NoteOff {
            channel,
            note,
            velocity: 64,
        },
    }
}

/// One call of `n` frames with `ev`; the output interleaved.
fn call(p: &OrbParams, core: &mut Core, n: usize, t: &HostTransport, ev: &[HostEvent]) -> Vec<f32> {
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    core.process_with(&mut l, &mut r, &p.values(), t, ev);
    l.into_iter().zip(r).flat_map(|(a, b)| [a, b]).collect()
}

/// A note held on each section's channel in note mode: the 303s' gates stay open, the 808's
/// conga and the 909's open hat ring on.
fn held() -> [HostEvent; 4] {
    [on(0, 0, 36), on(0, 1, 43), on(0, 2, 64), on(0, 3, 46)]
}

#[test]
fn panic_lets_go_of_held_notes_and_stops_every_sound_in_note_mode() {
    for panic in [false, true] {
        let p = OrbParams::new();
        assert_eq!(p.mode(), Mode::Note);
        let mut core = activate(&p, 44_100);
        call(&p, &mut core, 4096, &STOPPED, &[]);
        let sounding = call(&p, &mut core, 2048, &STOPPED, &held());
        assert!(peak(&sounding) > 0.05, "{}", peak(&sounding));
        let values = p.values();
        if panic {
            p.panic();
        }
        // the blocks already rendered (one ahead, at most one more) still play
        let edge = call(&p, &mut core, 192, &STOPPED, &[]);
        let next = call(&p, &mut core, 4096, &STOPPED, &[]);
        let later = call(&p, &mut core, 20_000, &STOPPED, &[]);
        if panic {
            assert!(
                peak(&edge[2 * 128..]) <= QUIET,
                "{}",
                peak(&edge[2 * 128..])
            );
            assert!(peak(&next) <= QUIET, "{}", peak(&next));
            assert!(peak(&later) <= QUIET, "{}", peak(&later));
            let s = core.audio().last_snapshot();
            assert!(s.sounding.iter().all(|s| s.mask == 0));
            // nothing else changed
            assert_eq!(p.values(), values);
            assert_eq!(p.mode(), Mode::Note);
            assert!(!s.playing);
            // a stray note-off of a held key brings nothing back; new notes play at once
            assert!(peak(&call(&p, &mut core, 4096, &STOPPED, &[off(0, 0, 36)])) <= QUIET);
            let again = call(&p, &mut core, 4096, &STOPPED, &[on(0, 0, 36), on(0, 3, 38)]);
            assert!(peak(&again) > 0.05, "{}", peak(&again));
        } else {
            // without it the 303s' held notes sound on
            assert!(peak(&later) > 0.05, "{}", peak(&later));
        }
    }
}

#[test]
fn a_panic_request_before_the_activation_does_nothing() {
    let p = OrbParams::new();
    p.panic();
    let mut core = activate(&p, 44_100);
    call(&p, &mut core, 4096, &STOPPED, &[]);
    let out = call(&p, &mut core, 8192, &STOPPED, &[on(0, 0, 36)]);
    assert!(peak(&out[4096..]) > 0.05, "the note sounds");
}

// ---- the MIDI output

/// The patterns' steps and the host's tempo (as the MIDI output's own test).
const STEPS: u8 = 8;
const BPM: f64 = 150.0;
const EVENT: u64 = 40_000;
/// How long after the Panic's call the note-offs may come: the blocks rendered ahead and the
/// latency.
const SLACK: u64 = 4 * 64 + 120;
const BUF: u64 = 101;

fn pattern_303(steps: &[[u8; 6]]) -> Box<[u8]> {
    let mut b = vec![0u8; clip::LEN_303];
    b[1] = STEPS;
    for (k, s) in steps.iter().enumerate() {
        b[2 + 6 * k..8 + 6 * k].copy_from_slice(s);
    }
    b.into()
}

fn pattern_drums(steps: &[[u8; 12]]) -> Box<[u8]> {
    let mut b = vec![0u8; clip::LEN_DRUM];
    b[1] = STEPS;
    for (k, s) in steps.iter().enumerate() {
        b[2 + 12 * k..14 + 12 * k].copy_from_slice(s);
    }
    b.into()
}

/// Latch Pattern Mode with patterns on all four sections; the first 303 always slides (its
/// note is always sounding), the drum machines hit on every step.
fn playing_instance() -> OrbParams {
    let p = OrbParams::new();
    p.set_mode(Mode::Latch);
    let slide: Vec<[u8; 6]> = (0..8).map(|k| [k * 2, 1, 0, 0, 0, 0]).collect();
    let plain: Vec<[u8; 6]> = (0..8).map(|k| [12 - k, 0, k % 2, 0, 0, 0]).collect();
    let hits: Vec<[u8; 12]> = (0..8)
        .map(|k| {
            let mut s = [0u8; 12];
            s[1 + k % 4] = 1;
            s
        })
        .collect();
    let patterns = [
        (Device::Tb303_1, pattern_303(&slide)),
        (Device::Tb303_2, pattern_303(&plain)),
        (Device::Tr808, pattern_drums(&hits)),
        (Device::Tr909, pattern_drums(&hits)),
    ];
    for (device, bytes) in patterns {
        p.edit(Command::Pattern {
            device,
            pattern: 0,
            bytes,
        })
        .unwrap();
    }
    p
}

#[derive(Clone, Copy, Debug)]
struct At {
    frame: u64,
    channel: u8,
    key: u8,
    velocity: u8,
}

fn positioned(start: u64) -> HostTransport {
    HostTransport {
        playing: true,
        tempo: Some(BPM),
        pos_beats: Some(start as f64 * BPM / 60.0 / 44_100.0),
    }
}

/// Runs the host playing for `frames` in calls of [`BUF`]; `panic_call` is the first frame of
/// the call before which the Panic is asked for. Returns the MIDI output and the audio.
fn run(p: &OrbParams, frames: u64, panic_call: Option<u64>) -> (Vec<At>, Vec<f32>) {
    let mut core = activate(p, 44_100);
    let mut out = Vec::new();
    let mut audio = Vec::new();
    let mut start = 0;
    while start < frames {
        let n = BUF.min(frames - start) as usize;
        if panic_call == Some(start) {
            p.panic();
        }
        audio.extend(call(p, &mut core, n, &positioned(start), &[]));
        core.midi_out(|e: OutNote| {
            out.push(At {
                frame: start + e.frame as u64,
                channel: e.channel,
                key: e.key,
                velocity: e.velocity,
            });
        });
        start += n as u64;
    }
    (out, audio)
}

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

#[test]
fn panic_ends_every_midi_output_note_and_the_song_plays_on() {
    let call_at = EVENT / BUF * BUF;
    let frames = EVENT + 40_000;
    let (plain, _) = run(&playing_instance(), frames, None);
    let p = playing_instance();
    let values = p.values();
    let (ev, audio) = run(&p, frames, Some(call_at));
    // the same notes up to the Panic
    let before = sounding(&ev, call_at);
    assert!(
        before.iter().any(|&(c, _)| c == 0),
        "the sliding 303's note sounds: {before:?}"
    );
    assert_eq!(before, sounding(&plain, call_at));
    // each of them ends within the blocks ahead, though the 303's pattern would hold it
    for &(c, k) in &before {
        assert!(
            ev.iter().any(|e| e.channel == c
                && e.key == k
                && e.velocity == 0
                && (call_at..call_at + SLACK).contains(&e.frame)),
            "no note-off for channel {c} key {k} after the Panic"
        );
    }
    let held_on = |ev: &[At]| {
        ev.iter()
            .filter(|e| e.channel == 0 && (call_at..call_at + SLACK).contains(&e.frame))
            .count()
    };
    assert!(
        held_on(&ev) > held_on(&plain),
        "the Panic adds the note-offs"
    );
    // the song plays on: the next steps' notes go out, on every section, as without the Panic
    let after = |ev: &[At]| -> Vec<(u64, u8, u8, u8)> {
        ev.iter()
            .filter(|e| e.velocity > 0 && e.frame >= call_at + 4096)
            .map(|e| (e.frame, e.channel, e.key, e.velocity))
            .collect()
    };
    let (a, b) = (after(&ev), after(&plain));
    assert!(!a.is_empty());
    for c in 0..4u8 {
        assert!(a.iter().any(|n| n.1 == c), "section {c} plays on");
    }
    assert_eq!(
        a, b,
        "the note-ons after the Panic are the run's without it"
    );
    // and they sound
    let late = &audio[2 * (call_at as usize + 8192)..];
    assert!(peak(late) > 0.05);
    assert_eq!(p.values(), values);
    assert_eq!(p.mode(), Mode::Latch);
}
