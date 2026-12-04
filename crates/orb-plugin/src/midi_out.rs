//! The plugin's MIDI output (this fork's addition, task-332 with task-331's recommended
//! answers; `docs/plugin.md` section 15, `docs/midi.md` 5.7): the notes the plugin's own
//! sequencers play, live, on the input's channels and notes, so that the host can record them or
//! drive other instruments.
//!
//! # Where the notes come from
//!
//! The step functions of the 303s, the 808 and the 909 (slot 1) record what they did in each
//! call that did something ([`orb_engine::frame::StepRecord`]: the step's bytes, whether the
//! 303's gate closed, whether the step was legato); they only write the record, so the audio is
//! the same with or without it. After each engine block [`MidiOut::block`] reads the four
//! records and turns each new one into notes with the drag-out's mapping
//! ([`crate::clip::key_303`], [`crate::clip::drum_note`]), so the output is the drag-out clip
//! ([`crate::clip::notes`]) as the engine plays it:
//!
//! - a 303 step that opens its gate with an attack is a note-on (a note still sounding is ended
//!   first); a legato step to another key is a note-on, and the key before ends [`clip::OVERLAP`]
//!   ticks later; a legato step to the same key (a tie) sends nothing; the gate's close is the
//!   note-off;
//! - a drum hit is a note-on, and its note-off comes [`clip::DRUM_LEN`] ticks later (the 909's flam
//!   is its velocity, not a second note).
//!
//! A tick is the song's (unshuffled) tick after the block: a note-off due at tick `t` goes out
//! in the first block whose tick is at or past `t`, as the engine's own steps do.
//!
//! # When nothing is sent
//!
//! Notes played into the plugin in note mode are never sent (they do not go through the step
//! functions). A section whose mixer channel is off (the mute), or whose pattern gate is closed
//! (Gate Pattern Mode), sends nothing, and its sounding notes end. Every sounding note ends when
//! the song stops (the host's Stop, the end of the preview), when the song's tick goes back (a
//! loop, a host's jump), when another song becomes current (a load, a state restore), and a
//! section's notes when its pattern changes. [`crate::core::Core::release_all`] ends the notes
//! the host has received, for a deactivation.
//!
//! # Timing
//!
//! The notes of engine block `m` are at the host frame where the block's first frame plays,
//! `ceil((64m + D) * rate / 44100)` (`D` the engine frames of delay: 64 at 44.1 kHz,
//! `64 + W` with the resampler), the same latency as the audio, which the host compensates.
//! A block is rendered before its host frame comes, so its notes wait in a queue until the
//! call that holds their frame ([`crate::core::Core::midi_out`]). Nothing allocates.

use orb_engine::frame::{Frame, StepRecord};
use orb_player::Audio;

use crate::clip::{self, Controls};

/// The notes queued at most (a block gives at most a few dozen).
pub const QUEUE: usize = 1024;
/// The note-offs waiting for their tick at most.
const PENDING: usize = 256;

/// A note the plugin sends: at `frame` of the call, on MIDI channel `channel` (0-based: 0..3
/// for 303-1, 303-2, 808, 909), key `key`, velocity `velocity`; velocity 0 is a note-off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutNote {
    pub frame: u32,
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
}

/// A queued note at an absolute host frame.
#[derive(Clone, Copy, Debug, Default)]
struct Queued {
    at: u64,
    channel: u8,
    key: u8,
    velocity: u8,
}

/// A note-off due at a tick.
#[derive(Clone, Copy, Debug, Default)]
struct Off {
    channel: u8,
    key: u8,
    due: i32,
}

/// The output's state: the queue, the note-offs waiting for their tick, what is sounding.
pub struct MidiOut {
    queue: Box<[Queued]>,
    head: usize,
    len: usize,
    pending: Box<[Off]>,
    pending_len: usize,
    /// The queued notes that are on (their note-on queued, their note-off not).
    on: [[bool; 128]; 4],
    /// The notes the host has received that are on.
    host_on: [[bool; 128]; 4],
    /// The 303s' sounding key (unclamped: a key outside 0..127 sounds, without a MIDI note).
    sounding: [Option<i32>; 2],
    /// The step record counts seen, per section.
    seen: [u64; 4],
    /// The patterns the sections played at the last block.
    patterns: [Option<u8>; 4],
    /// The current song's generation ([`orb_player::Snapshot::generation`]).
    generation: u32,
    /// The song's tick after the last block.
    tick: i32,
}

impl MidiOut {
    /// The output of an activation whose current song is `audio`'s.
    pub fn new(audio: &Audio) -> MidiOut {
        let f = &audio.current().frame;
        MidiOut {
            queue: vec![Queued::default(); QUEUE].into_boxed_slice(),
            head: 0,
            len: 0,
            pending: vec![Off::default(); PENDING].into_boxed_slice(),
            pending_len: 0,
            on: [[false; 128]; 4],
            host_on: [[false; 128]; 4],
            sounding: [None; 2],
            seen: std::array::from_fn(|c| f.devices.channels[c].step_record().count),
            patterns: std::array::from_fn(|c| f.devices.channels[c].playing_pattern()),
            generation: audio.last_snapshot().generation,
            tick: f.seq.tick_pos(),
        }
    }

    fn push(&mut self, at: u64, channel: u8, key: u8, velocity: u8) {
        if self.len == QUEUE {
            // not reached (a block queues a few dozen notes and the queue is emptied every
            // call); dropped rather than allocate
            return;
        }
        self.queue[(self.head + self.len) % QUEUE] = Queued {
            at,
            channel,
            key,
            velocity,
        };
        self.len += 1;
    }

    /// A note-off of `key` on `c`, when it is on.
    fn off(&mut self, at: u64, c: usize, key: i32) {
        let Ok(k) = u8::try_from(key) else {
            return;
        };
        if k < 128 && self.on[c][k as usize] {
            self.on[c][k as usize] = false;
            self.push(at, c as u8, k, 0);
        }
    }

    /// A note-on of `key` on `c` (one still on ends first; its waiting note-off goes).
    fn note_on(&mut self, at: u64, c: usize, key: i32, velocity: u8) {
        let Ok(k) = u8::try_from(key) else {
            return;
        };
        if k >= 128 {
            return;
        }
        self.drop_pending(c, Some(k));
        self.off(at, c, key);
        self.on[c][k as usize] = true;
        self.push(at, c as u8, k, velocity.clamp(1, 127));
    }

    /// Forgets the waiting note-offs of section `c` (of `key` only, when given).
    fn drop_pending(&mut self, c: usize, key: Option<u8>) {
        let mut i = 0;
        while i < self.pending_len {
            let o = self.pending[i];
            if o.channel as usize == c && key.is_none_or(|k| k == o.key) {
                self.pending_len -= 1;
                self.pending[i] = self.pending[self.pending_len];
            } else {
                i += 1;
            }
        }
    }

    /// A note-off of `key` on `c` at tick `due`.
    fn later(&mut self, c: usize, key: i32, due: i32) {
        let Ok(k) = u8::try_from(key) else {
            return;
        };
        if k >= 128 {
            return;
        }
        self.drop_pending(c, Some(k));
        if self.pending_len < PENDING {
            self.pending[self.pending_len] = Off {
                channel: c as u8,
                key: k,
                due,
            };
            self.pending_len += 1;
        }
    }

    /// Every note of section `c` ends.
    fn section_off(&mut self, at: u64, c: usize) {
        self.drop_pending(c, None);
        if c < 2 {
            self.sounding[c] = None;
        }
        for k in 0..128 {
            self.off(at, c, k);
        }
    }

    /// Every note ends.
    fn all_off(&mut self, at: u64) {
        for c in 0..4 {
            self.section_off(at, c);
        }
    }

    /// This fork's Panic, before the engine block whose first frame plays at host frame `at`:
    /// a note-off at `at` for every note that is on (queued, or received by the host), and the
    /// waiting note-offs and the 303s' sounding keys are forgotten. The notes of later blocks
    /// go out as before.
    pub fn panic(&mut self, at: u64) {
        self.all_off(at);
    }

    /// After an engine block, the first frame of which plays at host frame `at`: the block's
    /// notes ([`MidiOut`]'s module doc).
    pub fn block(&mut self, audio: &Audio, at: u64) {
        let e = audio.current();
        let f = &e.frame;
        let generation = audio.last_snapshot().generation;
        if generation != self.generation {
            // another song: its records count from 0
            self.generation = generation;
            self.all_off(at);
            self.seen = [0; 4];
        }
        let playing = e.playing();
        let tick = f.seq.tick_pos();
        if !playing || tick < self.tick {
            self.all_off(at);
        }
        self.tick = tick;
        // the note-offs whose tick has come
        let mut i = 0;
        while i < self.pending_len {
            let o = self.pending[i];
            if o.due <= tick {
                self.pending_len -= 1;
                self.pending[i] = self.pending[self.pending_len];
                self.off(at, o.channel as usize, o.key as i32);
            } else {
                i += 1;
            }
        }
        for c in 0..4 {
            self.section(f, c, playing, at);
        }
    }

    fn section(&mut self, f: &Frame, c: usize, playing: bool, at: u64) {
        let d = &f.devices.channels[c];
        let r = d.step_record();
        let new = r.count != self.seen[c];
        self.seen[c] = r.count;
        let pattern = d.playing_pattern();
        if pattern != self.patterns[c] {
            self.patterns[c] = pattern;
            self.section_off(at, c);
        }
        let muted = f.devices.mixer.live.channels[c].enabled == 0 || d.gate().closed();
        if muted || !playing {
            self.section_off(at, c);
            return;
        }
        if !new {
            return;
        }
        if c < 2 {
            self.tb303(c, &r, at);
        } else {
            let controls = Controls {
                switches_808: clip::switches_808(d.live()),
                ..Controls::default()
            };
            if r.len != 12 {
                return;
            }
            let step = r.bytes;
            for i in 1..12 {
                if let Some((key, velocity)) = clip::drum_note(c, i, &step, &controls) {
                    self.note_on(at, c, key as i32, velocity);
                    self.later(c, key as i32, r.tick.saturating_add(clip::DRUM_LEN as i32));
                }
            }
        }
    }

    /// A 303's step record (see the module doc; the drag-out's rules, [`crate::clip`]).
    fn tb303(&mut self, c: usize, r: &StepRecord, at: u64) {
        if r.closed
            && let Some(k) = self.sounding[c].take()
        {
            self.off(at, c, k);
        }
        if r.len != 6 {
            return;
        }
        let step: [u8; 6] = std::array::from_fn(|i| r.bytes[i]);
        let key = clip::key_303(&step);
        let velocity = clip::velocity_303(&step);
        match self.sounding[c] {
            Some(old) if r.legato => {
                if old != key {
                    // the glide: the new key, and the old one ends a little later
                    self.note_on(at, c, key, velocity);
                    self.later(c, old, r.tick.saturating_add(clip::OVERLAP as i32));
                    self.sounding[c] = Some(key);
                }
            }
            _ => {
                if let Some(old) = self.sounding[c].take() {
                    self.off(at, c, old);
                }
                // a played step attacks; a rest opens nothing (a rest after a slide whose gate
                // closed attacks in the engine without a sounding note before it: the clip's
                // attacking note, `docs/midi.md` 5.6)
                if step[5] == 0 {
                    self.note_on(at, c, key, velocity);
                    self.sounding[c] = Some(key);
                }
            }
        }
    }

    /// Hands out the queued notes before host frame `end`, at their frame after `start` (the
    /// call's first frame; an earlier one at 0).
    pub fn drain(&mut self, start: u64, end: u64, mut f: impl FnMut(OutNote)) {
        while self.len > 0 {
            let q = self.queue[self.head];
            if q.at >= end {
                break;
            }
            self.head = (self.head + 1) % QUEUE;
            self.len -= 1;
            let on = &mut self.host_on[q.channel as usize][q.key as usize];
            if q.velocity == 0 && !*on {
                continue;
            }
            *on = q.velocity > 0;
            f(OutNote {
                frame: q.at.saturating_sub(start) as u32,
                channel: q.channel,
                key: q.key,
                velocity: q.velocity,
            });
        }
    }

    /// A note-off at frame 0 for every note the host has received that is on; the queue is
    /// emptied (for a deactivation).
    pub fn release_all(&mut self, mut f: impl FnMut(OutNote)) {
        for (c, keys) in self.host_on.iter_mut().enumerate() {
            for (k, on) in keys.iter_mut().enumerate() {
                if std::mem::take(on) {
                    f(OutNote {
                        frame: 0,
                        channel: c as u8,
                        key: k as u8,
                        velocity: 0,
                    });
                }
            }
        }
        self.len = 0;
        self.pending_len = 0;
        self.on = [[false; 128]; 4];
        self.sounding = [None; 2];
    }
}
