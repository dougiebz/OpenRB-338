//! The effect plugins' process side (task-351): the engine's effect in 64-frame blocks at
//! 44.1 kHz ([`Unit`], [`Dsp`]), and around it, at other host rates, the rate conversion
//! ([`FxCore`]).
//!
//! # The blocks
//!
//! Before each block the parameters that changed are set on the effect (its controller
//! messages, as the panel's), and every 16th block the effects' meter update runs and the
//! delay's send gain is taken, as ReBirth's mixer update does. The block context is the
//! engine's: the tables, the meter index (advanced by 23 a block), the tempo and the tick.
//!
//! # Host sync
//!
//! Each call records the host's transport at its first frame. Block `m` starts at host frame
//! `h = 64m * rate / 44100` of the input; the record in force there gives the tempo (the host's,
//! rounded to BPM*1000; 120 BPM when the host reports none) and, while the host plays with a
//! position, the tick: `192 * beats` at `h`, plus one block at the tempo, as the instrument's
//! note-mode clock gives its PCF (`orb_engine::frame::NoteClock::At`). Otherwise the clock
//! runs on at the tempo from where it was. The PCF reads the tick, the delay the tempo.
//!
//! # Rates
//!
//! At 44.1 kHz the input goes to the effect in blocks and the output is the effect's, 64
//! frames late: the reported latency. At other rates the input is resampled to 44.1 kHz with
//! the instrument's windowed-sinc kernel (`crate::resample::weights`), the effect runs, and its
//! output is resampled back with the same kernel; the output is the effect's signal `L` host
//! frames late (`L`, an integer, the reported latency), so that every engine frame a host frame
//! needs has been processed by then. Everything is computed from the frame indexes, so the
//! output does not depend on how the host splits its buffers. Nothing here allocates after
//! [`FxCore::new`].

use std::sync::Arc;

use orb_engine::comp::Compressor;
use orb_engine::delay::Delay;
use orb_engine::dist::Distortion;
use orb_engine::frame::{BLOCK, Block, BlockContext, GUARD, InsertEffect, SendEffect, SongDevice};
use orb_engine::pcf::Pcf;
use orb_engine::process::ProcessState;
use orb_engine::seq::{TEMPO_STEP, trunc};
use orb_engine::tables::Tables;

use super::{Effect, MAX_PARAMS, What};
use crate::core::{HostTransport, TICKS_PER_BEAT};
use crate::resample::{CUTOFF, ENGINE_RATE, HALF, MAX_TABLE_PHASES, weights};

/// The tempo when the host reports none (BPM*1000): ReBirth's new song's.
pub const DEFAULT_TEMPO: u32 = 120_000;
/// The meter index step per block (`add eax, 17h` at 0x10013481).
const METER_STEP: usize = 23;
/// The effects' update period in blocks (the mixer update, `counter & 15`).
const UPDATE_PERIOD: u64 = 16;
/// The transport records kept (as the instrument's).
const RECORDS: usize = 1024;
/// The largest tick the clock takes from the host.
const MAX_TICK: f64 = 1.0e9;

/// The engine's effect: two copies (left, right) of an insert, or the delay with its send bus.
pub enum Unit {
    Pcf(Box<[Pcf; 2]>),
    Distortion(Box<[Distortion; 2]>),
    Compressor(Box<[Compressor; 2]>),
    Delay {
        delay: Box<Delay>,
        /// The send bus (`song+0x160C`), [`GUARD`] between blocks as the delay leaves it.
        send: Box<Block>,
        /// The send gain, `T[127] * T[send] + 1e-6` (the mixer update's 0x10012CCD for a
        /// channel at full level), taken every 16 blocks.
        gain: f32,
        /// The send byte the gain was taken from last.
        level: u8,
    },
}

impl Unit {
    pub fn new(effect: Effect) -> Unit {
        match effect {
            Effect::Pcf => Unit::Pcf(Box::new([Pcf::new(), Pcf::new()])),
            Effect::Distortion => {
                Unit::Distortion(Box::new([Distortion::new(), Distortion::new()]))
            }
            Effect::Compressor => {
                Unit::Compressor(Box::new([Compressor::new(), Compressor::new()]))
            }
            // a delay line of its own (the engine's process global, fresh: all zero)
            Effect::Delay => Unit::Delay {
                delay: Box::new(Delay::new(ProcessState::new())),
                send: Box::new([GUARD; BLOCK]),
                gain: 0.0,
                level: super::SEND_DEFAULT,
            },
        }
    }

    /// The controller message `{ctrl, value}` (slot 11), on both copies.
    pub fn set_param(&mut self, ctrl: u8, value: u8) {
        match self {
            Unit::Pcf(u) => u.iter_mut().for_each(|e| e.set_param(ctrl, value)),
            Unit::Distortion(u) => u.iter_mut().for_each(|e| e.set_param(ctrl, value)),
            Unit::Compressor(u) => u.iter_mut().for_each(|e| e.set_param(ctrl, value)),
            Unit::Delay { delay, .. } => delay.set_param(ctrl, value),
        }
    }

    /// The live controller bytes (the first copy's).
    pub fn live(&self) -> &[u8] {
        match self {
            Unit::Pcf(u) => u[0].live(),
            Unit::Distortion(u) => u[0].live(),
            Unit::Compressor(u) => u[0].live(),
            Unit::Delay { delay, .. } => delay.live(),
        }
    }

    /// The mixer update's part (every 16 blocks): slot 16 of the inserts, the delay's send gain.
    fn update(&mut self, ctx: &BlockContext) {
        match self {
            Unit::Pcf(u) => u.iter_mut().for_each(|e| e.update(ctx)),
            Unit::Distortion(u) => u.iter_mut().for_each(|e| e.update(ctx)),
            Unit::Compressor(u) => u.iter_mut().for_each(|e| e.update(ctx)),
            Unit::Delay { gain, level, .. } => {
                let t = &ctx.tables.level;
                *gain = send_gain(t, *level);
            }
        }
    }

    /// One block in place.
    fn process(&mut self, l: &mut Block, r: &mut Block, ctx: &BlockContext) {
        match self {
            Unit::Pcf(u) => {
                let [a, b] = &mut **u;
                a.process(l, ctx);
                b.process(r, ctx);
            }
            Unit::Distortion(u) => {
                let [a, b] = &mut **u;
                a.process(l, ctx);
                b.process(r, ctx);
            }
            Unit::Compressor(u) => {
                let [a, b] = &mut **u;
                a.process(l, ctx);
                b.process(r, ctx);
            }
            Unit::Delay {
                delay, send, gain, ..
            } => {
                feed_send(send, l, r, *gain);
                delay.process(send, l, r, ctx);
            }
        }
    }
}

/// The delay's send gain for send byte `level`: `f32(T[127] * T[level] + 1e-6)`, the mixer
/// update's (0x10012CCD) for a channel at level 127, where `T[127]` is 1.
pub fn send_gain(t: &[f32; 128], level: u8) -> f32 {
    (t[127] as f64 * t[level.min(127) as usize] as f64 + GUARD as f64) as f32
}

/// The send bus fed with the mono mix of `l` and `r`: `send += f32((l + r) / 2) * gain`, the
/// mixer block's `send += bus * sendGain` (0x10013650) with the mix as the bus. For a mono input
/// the mix is the input itself, bit for bit.
pub fn feed_send(send: &mut Block, l: &Block, r: &Block, gain: f32) {
    let g = gain as f64;
    for ((s, &a), &b) in send.iter_mut().zip(l.iter()).zip(r.iter()) {
        let m = ((a as f64 + b as f64) * 0.5) as f32;
        *s = (m as f64 * g + *s as f64) as f32;
    }
}

/// An output sample with a subnormal value flushed to zero (its sign kept). The engine's
/// filters decay into subnormals on silence (the instrument's output goes through int16, which
/// takes them to 0); a host must not get them (clap-validator's process tests). Every other
/// value passes unchanged.
pub fn flush(x: f32) -> f32 {
    if x.is_subnormal() {
        0.0f32.copysign(x)
    } else {
        x
    }
}

/// The tempo and the host's tick at a block's start.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlockSync {
    /// BPM*1000, the host's or [`DEFAULT_TEMPO`].
    pub tempo: u32,
    /// The host's position in ticks (192 a quarter note) while it plays with one.
    pub host_tick: Option<f64>,
}

/// The effect at 44.1 kHz: the unit, its parameters and its clock.
pub struct Dsp {
    tables: Arc<Tables>,
    effect: Effect,
    unit: Unit,
    /// The parameter values the unit has (`i32::MIN` before the first block).
    applied: [i32; MAX_PARAMS],
    blocks: u64,
    meter_index: usize,
    /// The fractional tick of the clock.
    clock: f64,
}

impl Dsp {
    pub fn new(effect: Effect, tables: Arc<Tables>) -> Dsp {
        Dsp {
            tables,
            effect,
            unit: Unit::new(effect),
            applied: [i32::MIN; MAX_PARAMS],
            blocks: 0,
            meter_index: 0,
            clock: 0.0,
        }
    }

    pub fn unit(&self) -> &Unit {
        &self.unit
    }

    /// The parameters that changed, set on the unit.
    fn apply(&mut self, values: &[i32]) {
        for (i, &v) in values.iter().enumerate().take(MAX_PARAMS) {
            if self.applied[i] == v {
                continue;
            }
            self.applied[i] = v;
            match what(self.effect, i) {
                Some(What::Ctrl(c)) => self.unit.set_param(c, v.clamp(0, 255) as u8),
                Some(What::Send) => {
                    if let Unit::Delay { level, .. } = &mut self.unit {
                        *level = v.clamp(0, 127) as u8;
                    }
                }
                None => {}
            }
        }
    }

    /// One block in place, with the parameter `values` (in the plugin's order) and the sync.
    pub fn block(&mut self, l: &mut Block, r: &mut Block, values: &[i32], sync: BlockSync) {
        self.apply(values);
        // the clock, as the note-mode clock: at the host's tick, then one block on
        if let Some(t) = sync.host_tick {
            self.clock = t;
        }
        self.clock += sync.tempo as i32 as f64 * TEMPO_STEP;
        let tick = trunc(self.clock);
        self.meter_index = (self.meter_index + METER_STEP) & (BLOCK - 1);
        let ctx = BlockContext {
            tables: &self.tables,
            meter_index: self.meter_index,
            tempo: sync.tempo,
            tick,
            stack_word: None,
        };
        if self.blocks.is_multiple_of(UPDATE_PERIOD) {
            self.unit.update(&ctx);
        }
        self.blocks += 1;
        self.unit.process(l, r, &ctx);
    }
}

/// What parameter `i` of `effect` sets, without allocating (the order of
/// [`Effect::params`]).
fn what(effect: Effect, i: usize) -> Option<What> {
    let n = effect.controllers() as usize;
    if i < n {
        Some(What::Ctrl(i as u8))
    } else if i == n && effect == Effect::Delay {
        Some(What::Send)
    } else {
        None
    }
}

/// The host's transport at the call that starts at input frame `start`.
#[derive(Clone, Copy, Debug, Default)]
struct Record {
    start: u64,
    t: HostTransport,
}

/// A windowed-sinc kernel for a fixed ratio: output frame `k` is the input at position
/// `k * num / den` (input frames), from the `2 * half` input frames around it.
struct Kernel {
    num: u64,
    den: u64,
    half: usize,
    cutoff: f64,
    table: Option<Box<[f64]>>,
    scratch: Box<[f64]>,
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

impl Kernel {
    /// From rate `from` to rate `to`: below the input's rate the cutoff falls to the output's
    /// Nyquist frequency and the kernel widens, as `crate::resample::Resampler::new` does.
    fn new(from: u64, to: u64) -> Kernel {
        let g = gcd(from, to);
        let (num, den) = (from / g, to / g);
        let ratio = num as f64 / den as f64;
        let scale = if ratio > 1.0 { 1.0 / ratio } else { 1.0 };
        let half = (HALF as f64 / scale).ceil() as usize;
        let cutoff = CUTOFF * scale;
        let table = (den <= MAX_TABLE_PHASES).then(|| {
            let mut t = vec![0.0; den as usize * 2 * half];
            for (p, w) in t.chunks_mut(2 * half).enumerate() {
                weights(den, half, cutoff, p as u64, w);
            }
            t.into_boxed_slice()
        });
        Kernel {
            num,
            den,
            half,
            cutoff,
            table,
            scratch: vec![0.0; 2 * half].into_boxed_slice(),
        }
    }

    /// The weights of phase `p` (the fraction `p / den` of an input frame).
    fn weights(&mut self, p: u64) -> &[f64] {
        let n = 2 * self.half;
        match &self.table {
            Some(t) => &t[p as usize * n..(p as usize + 1) * n],
            None => {
                weights(self.den, self.half, self.cutoff, p, &mut self.scratch);
                &self.scratch
            }
        }
    }
}

/// The rate conversion around the effect at a host rate other than 44.1 kHz.
struct Converted {
    /// Host to engine and engine to host.
    down: Kernel,
    up: Kernel,
    /// The last host frames of the input, by `frame & in_mask`.
    input: Box<[[f32; 2]]>,
    in_mask: usize,
    /// The next engine frame to make from the input.
    next_engine: u64,
    /// The engine block being filled, and how far.
    block: [Block; 2],
    fill: usize,
    /// The processed engine frames, by `frame & out_mask`.
    output: Box<[[f32; 2]]>,
    out_mask: usize,
    /// The engine frames processed (the next one to come).
    processed: u64,
    /// The latency in host frames.
    latency: u64,
}

impl Converted {
    fn new(rate: u32) -> Converted {
        let down = Kernel::new(rate as u64, ENGINE_RATE as u64);
        let up = Kernel::new(ENGINE_RATE as u64, rate as u64);
        // engine frame e needs the host frames up to `e * rate / 44100 + half_d`; host frame j
        // needs the engine frames up to `(j - L) * 44100 / rate + half_u`, processed only when
        // their block is complete (63 frames more): L covers both
        let r = rate as f64 / ENGINE_RATE as f64;
        let latency = down.half as u64 + ((up.half + BLOCK) as f64 * r).ceil() as u64 + 2;
        let in_cap = (4 * down.half + 16).next_power_of_two();
        let out_cap = (4 * up.half + 8 * BLOCK + 4 * (latency as usize)).next_power_of_two();
        Converted {
            down,
            up,
            input: vec![[0.0; 2]; in_cap].into_boxed_slice(),
            in_mask: in_cap - 1,
            next_engine: 0,
            block: [[0.0; BLOCK]; 2],
            fill: 0,
            output: vec![[0.0; 2]; out_cap].into_boxed_slice(),
            out_mask: out_cap - 1,
            processed: 0,
            latency,
        }
    }
}

/// How the host's frames reach the effect.
enum Path {
    /// 44.1 kHz: blocks of the input itself; `output` is the last processed block, played
    /// while the next one fills.
    Direct {
        block: Box<[Block; 2]>,
        output: Box<[Block; 2]>,
        fill: usize,
    },
    Converted(Box<Converted>),
}

/// The effect for one host rate.
pub struct FxCore {
    dsp: Dsp,
    rate: u32,
    path: Path,
    records: Box<[Record]>,
    next: usize,
    len: usize,
    /// The host frames taken so far.
    frames: u64,
    /// The engine blocks processed so far.
    blocks: u64,
}

impl FxCore {
    pub fn new(effect: Effect, rate: u32, tables: Arc<Tables>) -> FxCore {
        let rate = rate.max(1);
        let path = if rate == ENGINE_RATE {
            Path::Direct {
                block: Box::new([[0.0; BLOCK]; 2]),
                output: Box::new([[0.0; BLOCK]; 2]),
                fill: 0,
            }
        } else {
            Path::Converted(Box::new(Converted::new(rate)))
        };
        FxCore {
            dsp: Dsp::new(effect, tables),
            rate,
            path,
            records: vec![Record::default(); RECORDS].into_boxed_slice(),
            next: 0,
            len: 0,
            frames: 0,
            blocks: 0,
        }
    }

    /// The latency in host frames: 64 at 44.1 kHz.
    pub fn latency(&self) -> u32 {
        match &self.path {
            Path::Direct { .. } => BLOCK as u32,
            Path::Converted(c) => c.latency as u32,
        }
    }

    pub fn dsp(&self) -> &Dsp {
        &self.dsp
    }

    fn record(&mut self, start: u64, t: HostTransport) {
        self.records[self.next] = Record { start, t };
        self.next = (self.next + 1) % RECORDS;
        self.len = (self.len + 1).min(RECORDS);
    }

    /// The record in force at host frame `h`: the newest that starts at or before it, else
    /// the oldest held.
    fn record_at(&self, h: f64) -> Record {
        let mut oldest = Record::default();
        for k in 1..=self.len {
            let r = self.records[(self.next + RECORDS - k) % RECORDS];
            if r.start as f64 <= h {
                return r;
            }
            oldest = r;
        }
        oldest
    }

    /// The tempo and the host's tick at the start of the next block.
    fn sync(&self) -> BlockSync {
        let h = (self.blocks * BLOCK as u64) as f64 * self.rate as f64 / ENGINE_RATE as f64;
        let rec = self.record_at(h);
        let host_tempo = rec.t.tempo.filter(|t| t.is_finite() && *t > 0.0);
        let tempo = match host_tempo {
            Some(t) => (t * 1000.0).round().clamp(1.0, u32::MAX as f64) as u32,
            None => DEFAULT_TEMPO,
        };
        let host_tick = match rec.t.pos_beats {
            Some(p) if rec.t.playing && p.is_finite() => {
                let bpm = tempo as f64 / 1000.0;
                let beats = p + (h - rec.start as f64) * bpm / 60.0 / self.rate as f64;
                Some((beats * TICKS_PER_BEAT).clamp(0.0, MAX_TICK))
            }
            _ => None,
        };
        BlockSync { tempo, host_tick }
    }

    /// Processes `l` and `r` in place (the host's input in, the effect's output out), with the
    /// parameter `values` of the call and the host's transport at its first frame.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], values: &[i32], t: &HostTransport) {
        self.record(self.frames, *t);
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let (yl, yr) = match self.path {
                Path::Direct { .. } => self.frame_direct(*a, *b, values),
                Path::Converted(_) => self.frame_converted(*a, *b, values),
            };
            *a = flush(yl);
            *b = flush(yr);
            self.frames += 1;
        }
    }

    /// One host frame at 44.1 kHz: takes the input frame, gives the output frame.
    fn frame_direct(&mut self, xl: f32, xr: f32, values: &[i32]) -> (f32, f32) {
        let Path::Direct {
            block,
            output,
            fill,
        } = &mut self.path
        else {
            unreachable!()
        };
        let k = *fill;
        let y = (output[0][k], output[1][k]);
        block[0][k] = xl;
        block[1][k] = xr;
        *fill += 1;
        if *fill == BLOCK {
            *fill = 0;
            let s = self.sync();
            let Path::Direct { block, output, .. } = &mut self.path else {
                unreachable!()
            };
            let [bl, br] = &mut **block;
            self.dsp.block(bl, br, values, s);
            **output = **block;
            self.blocks += 1;
        }
        y
    }

    /// One host frame at another rate (host frame `self.frames`).
    fn frame_converted(&mut self, xl: f32, xr: f32, values: &[i32]) -> (f32, f32) {
        let j = self.frames as i64;
        {
            let Path::Converted(c) = &mut self.path else {
                unreachable!()
            };
            c.input[j as usize & c.in_mask] = [xl, xr];
        }
        // every engine frame whose host frames are all in
        loop {
            let Path::Converted(c) = &mut self.path else {
                unreachable!()
            };
            let pos = c.next_engine as u128 * c.down.num as u128;
            let base = (pos / c.down.den as u128) as i64;
            let phase = (pos % c.down.den as u128) as u64;
            if base + c.down.half as i64 > j {
                break;
            }
            let first = base - c.down.half as i64 + 1;
            let (in_mask, input) = (c.in_mask, &c.input);
            let w = c.down.weights(phase);
            let (mut sl, mut sr) = (0.0f64, 0.0f64);
            for (i, &k) in w.iter().enumerate() {
                let f = first + i as i64;
                if f >= 0 {
                    let [a, b] = input[f as usize & in_mask];
                    sl += k * a as f64;
                    sr += k * b as f64;
                }
            }
            c.block[0][c.fill] = sl as f32;
            c.block[1][c.fill] = sr as f32;
            c.fill += 1;
            c.next_engine += 1;
            if c.fill < BLOCK {
                continue;
            }
            c.fill = 0;
            let s = self.sync();
            let Path::Converted(c) = &mut self.path else {
                unreachable!()
            };
            let [bl, br] = &mut c.block;
            self.dsp.block(bl, br, values, s);
            for k in 0..BLOCK {
                let e = c.processed + k as u64;
                c.output[e as usize & c.out_mask] = [c.block[0][k], c.block[1][k]];
            }
            c.processed += BLOCK as u64;
            self.blocks += 1;
        }
        let Path::Converted(c) = &mut self.path else {
            unreachable!()
        };
        // the output frame: the effect's signal L host frames back
        let num = (j as i128 - c.latency as i128) * c.up.num as i128;
        let den = c.up.den as i128;
        let base = num.div_euclid(den) as i64;
        let phase = num.rem_euclid(den) as u64;
        let first = base - c.up.half as i64 + 1;
        debug_assert!(
            base + (c.up.half as i64) < c.processed as i64,
            "an engine frame not yet processed"
        );
        let (out_mask, processed) = (c.out_mask, c.processed as i64);
        let output = &c.output;
        let w = c.up.weights(phase);
        let (mut sl, mut sr) = (0.0f64, 0.0f64);
        for (i, &k) in w.iter().enumerate() {
            let f = first + i as i64;
            if f >= 0 && f < processed {
                let [a, b] = output[f as usize & out_mask];
                sl += k * a as f64;
                sr += k * b as f64;
            }
        }
        (sl as f32, sr as f32)
    }

    /// The exact delay of the output in host frames (the reported latency is this, rounded up
    /// at 44.1 kHz it is 64 exactly).
    pub fn delay_frames(&self) -> u64 {
        self.latency() as u64
    }
}

#[cfg(test)]
mod tests;
