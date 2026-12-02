//! This fork's Panic (`Command::Panic`): every held note-mode note is let go and every sound
//! stops at once (the four sections' voices, the delay's tail), while the transport, the
//! position, the patterns and the controls stay as they were.

mod common;

use common::{run, samples, send, tables};
use orb_engine::song::Device;
use orb_player::{Audio, Command, Player};

/// The loudest output after a Panic: one int16 step. The engine's denormal guards (1e-6 added
/// to the 303's amp, the refilled delay line) leave values far below it, so the output is 0.
const QUIET: i32 = 1;

const SECTIONS: [Device; 4] = [
    Device::Tb303_1,
    Device::Tb303_2,
    Device::Tr808,
    Device::Tr909,
];

fn note(p: &mut Player, device: Device, note: u8, velocity: u8) {
    send(
        p,
        Command::Note {
            device,
            note,
            velocity,
        },
    );
}

fn peak(x: &[i16]) -> i32 {
    x.iter().map(|v| (*v as i32).abs()).max().unwrap_or(0)
}

fn player() -> (Player, Audio) {
    let (p, mut a) = Player::new(tables(), Some(samples()));
    run(&mut a, 1);
    (p, a)
}

/// Notes held on all four sections: the 303s' gates stay open (they sound until let go), the
/// 808's conga and the 909's open hat ring on.
fn hold_all(p: &mut Player) {
    note(p, Device::Tb303_1, 36, 100);
    note(p, Device::Tb303_2, 43, 100);
    note(p, Device::Tr808, 64, 127);
    note(p, Device::Tr909, 46, 120);
}

#[test]
fn panic_lets_go_of_held_notes_and_silences_every_section() {
    for panic in [false, true] {
        let (mut p, mut a) = player();
        hold_all(&mut p);
        let held = run(&mut a, 2);
        assert!(peak(&held) > 1000, "{}", peak(&held));
        let snap = *p.snapshot();
        assert_ne!(snap.sounding[2].mask, 0);
        assert_ne!(snap.sounding[3].mask, 0);
        if panic {
            send(&mut p, Command::Panic);
        }
        // the Panic applies at the next call's start: nothing of the call sounds
        let next = run(&mut a, 1);
        let later = run(&mut a, 20);
        let after = *p.snapshot();
        if panic {
            assert!(peak(&next) <= QUIET, "the call after: {}", peak(&next));
            assert!(peak(&later) <= QUIET, "later: {}", peak(&later));
            assert!(after.sounding.iter().all(|s| s.mask == 0));
            // nothing else changed: the controls, the mixer, the transport
            assert_eq!(after.live, snap.live);
            assert_eq!(after.mixer, snap.mixer);
            assert_eq!(after.patterns, snap.patterns);
            assert_eq!(
                (after.playing, after.tick, after.tempo, after.song_mode),
                (snap.playing, snap.tick, snap.tempo, snap.song_mode)
            );
            // the sections play again at once
            note(&mut p, Device::Tb303_1, 36, 100);
            note(&mut p, Device::Tr909, 38, 100);
            let again = run(&mut a, 2);
            assert!(peak(&again) > 1000, "{}", peak(&again));
        } else {
            // without it the 303s' held notes sound on
            assert!(peak(&later) > 1000, "{}", peak(&later));
        }
    }
}

#[test]
fn panic_lets_go_of_each_sections_held_note() {
    // one section at a time: after the Panic its held note does not come back when another
    // note of the section is let go (the 303's held-key list is empty)
    for d in SECTIONS {
        let (mut p, mut a) = player();
        let key = match d {
            Device::Tr808 => 64,
            Device::Tr909 => 46,
            _ => 36,
        };
        note(&mut p, d, key, 100);
        assert!(peak(&run(&mut a, 2)) > 500, "{d:?}");
        send(&mut p, Command::Panic);
        assert!(peak(&run(&mut a, 1)) <= QUIET, "{d:?}");
        // a stray note-off of the key afterwards changes nothing
        note(&mut p, d, key, 0);
        assert!(peak(&run(&mut a, 10)) <= QUIET, "{d:?}");
    }
}

#[test]
fn panic_silences_the_delay_tail() {
    for panic in [false, true] {
        let (mut p, mut a) = player();
        // the 909's channel into the delay at full send, a long feedback
        send(
            &mut p,
            Command::MixerChannel {
                channel: 3,
                field: 3,
                value: 127,
            },
        );
        send(
            &mut p,
            Command::DeviceParam {
                device: Device::Delay,
                ctrl: orb_engine::delay::FEEDBACK as u8,
                value: 110,
            },
        );
        run(&mut a, 4);
        note(&mut p, Device::Tr909, 38, 127);
        // until the snare's voice has ended: what sounds then is the delay's tail
        let mut calls = 0;
        loop {
            run(&mut a, 1);
            calls += 1;
            assert!(calls < 400, "the snare ends");
            if p.snapshot().sounding[3].mask == 0 {
                break;
            }
        }
        let tail = run(&mut a, 2);
        assert!(peak(&tail) > 100, "the tail rings: {}", peak(&tail));
        if panic {
            send(&mut p, Command::Panic);
        }
        let next = run(&mut a, 1);
        let later = run(&mut a, 40);
        if panic {
            assert!(peak(&next) <= QUIET, "{}", peak(&next));
            assert!(peak(&later) <= QUIET, "{}", peak(&later));
        } else {
            assert!(peak(&next) > 100, "{}", peak(&next));
        }
    }
}

/// A 909 pattern of 16 steps: the snare on every fourth step, nothing else.
fn snares() -> Box<[u8]> {
    let mut b = vec![0u8; 2 + 16 * 12];
    b[1] = 16;
    for k in (0..16).step_by(4) {
        b[2 + 12 * k + 2] = 1;
    }
    b.into()
}

/// The empty song with the snare pattern playing: the output and the snapshot's tick after
/// each call, a Panic sent before call `panic_at`.
fn play(panic_at: Option<usize>) -> (Vec<Vec<i16>>, Vec<i32>, Player) {
    let (mut p, mut a) = player();
    send(
        &mut p,
        Command::Pattern {
            device: Device::Tr909,
            pattern: 0,
            bytes: snares(),
        },
    );
    send(&mut p, Command::Play);
    let mut out = Vec::new();
    let mut ticks = Vec::new();
    for c in 0..60 {
        if panic_at == Some(c) {
            send(&mut p, Command::Panic);
        }
        out.push(run(&mut a, 1));
        let s = p.snapshot();
        assert!(s.playing, "call {c}: the song plays");
        ticks.push(s.tick);
    }
    (out, ticks, p)
}

#[test]
fn the_song_plays_its_next_steps_after_a_panic() {
    let (plain, plain_ticks, mut plain_p) = play(None);
    assert!(
        plain.iter().take(8).any(|c| peak(c) > 1000),
        "the snares sound"
    );
    // a Panic while a snare rings
    let at = (0..60).find(|&c| peak(&plain[c]) > 1000).unwrap() + 1;
    assert!(peak(&plain[at]) > 0);
    let (panicked, ticks, mut p) = play(Some(at));
    // the transport does not move or stop
    assert_eq!(ticks, plain_ticks);
    // silent from the Panic until the next snare
    assert!(peak(&panicked[at]) <= QUIET || ticks[at] % 192 < ticks[at - 1] % 192);
    // the next steps play as in the run without the Panic: from the next snare on, every
    // sample within one int16 step of it (the Panic zeroed state that the run without it keeps
    // at the denormal guards' level, which moves a rounding now and then)
    let next = (at + 1..60).find(|&c| peak(&panicked[c]) > 1000).unwrap();
    assert!(next < at + 30, "the next snare comes within a bar");
    assert_eq!(peak(&panicked[next]), peak(&plain[next]));
    for c in next..60 {
        let d = panicked[c]
            .iter()
            .zip(&plain[c])
            .map(|(x, y)| (*x as i32 - *y as i32).abs())
            .max()
            .unwrap();
        assert!(d <= QUIET, "call {c}: {d}");
    }
    // nothing else changed
    assert_eq!(p.snapshot().live, plain_p.snapshot().live);
    assert_eq!(p.snapshot().patterns, plain_p.snapshot().patterns);
}

/// On the engine itself: the Panic leaves the four sections' patterns, every device's live
/// and pattern-mode parameters, the mixer and the transport as they were.
#[test]
fn the_engines_panic_changes_no_pattern_or_parameter() {
    let (p, _a) = player();
    let mut e = p.build_new(Some(samples()));
    e.pattern(Device::Tr909, 0, &snares());
    e.device_param(Device::Tb303_1, 3, 99);
    e.mixer_channel(2, 3, 77);
    e.play();
    let mut buf = vec![0i16; 2 * 4096];
    e.render(&mut buf, 4096);
    e.live_note(Device::Tb303_2, 40, 100);
    let devices = [
        Device::Mixer,
        Device::Tb303_1,
        Device::Tb303_2,
        Device::Tr808,
        Device::Tr909,
        Device::Delay,
        Device::Distortion,
        Device::Pcf,
        Device::Compressor,
    ];
    let state = |e: &mut orb_engine::frame::Engine| {
        let params: Vec<(Vec<u8>, Vec<u8>)> = devices
            .iter()
            .map(|&d| {
                let dev = e.frame.devices.device_mut(d);
                (dev.live().to_vec(), dev.pattern_params().to_vec())
            })
            .collect();
        let patterns: Vec<Vec<u8>> = (0..4)
            .map(|c| {
                e.frame.devices.channels[c]
                    .patterns_mut()
                    .map(|p| p.to_vec())
                    .unwrap_or_default()
            })
            .collect();
        let g = &e.frame.seq.globals;
        (
            params,
            patterns,
            e.frame.devices.mixer.live,
            (g.play, g.tempo, g.shuffle, e.frame.seq.pos.to_bits()),
        )
    };
    let before = state(&mut e);
    e.panic();
    assert_eq!(state(&mut e), before);
}
