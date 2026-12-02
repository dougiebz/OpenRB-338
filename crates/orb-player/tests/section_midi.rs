//! This fork's per-section MIDI activity counts (`Snapshot::section_midi_in`): a message on a
//! section's channel (0-based 0..=3: 303-1, 303-2, 808, 909) counts there and nowhere else, any
//! other channel counts nowhere, and the counts change nothing that is rendered.

mod common;

use common::{manifest, run, samples, send, song, tables};
use orb_player::{Command, Player};

#[test]
fn each_section_counts_its_own_channel() {
    let (mut p, mut a) = Player::new(tables(), Some(samples()));
    run(&mut a, 1);
    assert_eq!(p.snapshot().section_midi_in, [0; 4]);
    a.section_midi_received(2);
    run(&mut a, 1);
    assert_eq!(
        p.snapshot().section_midi_in,
        [0, 0, 1, 0],
        "channel 3: the 808"
    );
    a.section_midi_received(15);
    a.section_midi_received(4);
    run(&mut a, 1);
    assert_eq!(
        p.snapshot().section_midi_in,
        [0, 0, 1, 0],
        "channels 5 and 16: none"
    );
    for c in 0..4 {
        a.section_midi_received(c);
    }
    run(&mut a, 1);
    assert_eq!(p.snapshot().section_midi_in, [1, 1, 2, 1]);
    assert_eq!(a.last_snapshot().section_midi_in, [1, 1, 2, 1]);
}

#[test]
fn the_counts_do_not_change_the_output() {
    let s = song(&manifest()["diag"]["303_slide_accent"]);
    let play = || {
        let (mut p, mut a) = Player::new(tables(), Some(samples()));
        assert!(p.load(&s, Some(samples())).is_ok());
        run(&mut a, 1);
        send(&mut p, Command::Play);
        (p, a)
    };
    let (_p1, mut a1) = play();
    let (_p2, mut a2) = play();
    let mut out = (Vec::new(), Vec::new());
    for _ in 0..8 {
        for c in 0..16 {
            a2.section_midi_received(c);
        }
        out.0.extend(run(&mut a1, 1));
        out.1.extend(run(&mut a2, 1));
    }
    assert!(out.0.iter().any(|&x| x != 0), "the song sounds");
    assert_eq!(out.0, out.1);
}
