//! The effect plugins' process side against the engine's effects (task-351 AC #2, #3, #4).

use super::*;
use crate::fx::{EFFECTS, Effect, FxParams};
use crate::instance::tables;

/// A deterministic test signal: two sines and a little noise, at `rate`, frame `j`.
fn signal(j: u64, rate: u32) -> f32 {
    let t = j as f64 / rate as f64;
    let mut x = (j.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f64 / (1u64 << 24) as f64;
    x = (x - 0.5) * 0.02;
    (0.35 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
        + 0.2 * (2.0 * std::f64::consts::PI * 1375.0 * t).sin()
        + x) as f32
}

/// Settings away from the defaults that make each effect work: (parameter index, value).
fn settings(e: Effect) -> Vec<(usize, i32)> {
    match e {
        // on, frequency, resonance, amount, wave, decay, low-pass
        Effect::Pcf => vec![(0, 1), (1, 50), (2, 90), (3, 100), (4, 7), (5, 60), (6, 1)],
        // on, 3 steps, sixteenths, feedback 90, pan 30, send 100
        Effect::Delay => vec![(0, 1), (1, 3), (2, 1), (3, 90), (4, 30), (5, 100)],
        // on, amount 100, shape 40
        Effect::Distortion => vec![(0, 1), (1, 100), (2, 40)],
        // on, ratio 110, threshold 20
        Effect::Compressor => vec![(0, 1), (1, 110), (2, 20)],
    }
}

/// The plugin's parameter values for `e` with [`settings`] applied.
fn values(e: Effect) -> [i32; MAX_PARAMS] {
    let mut v = FxParams::new(e).values();
    for (i, x) in settings(e) {
        v[i] = x;
    }
    v
}

/// Runs the plugin's process side over `l`, `r` in calls of varying length.
fn run(e: Effect, rate: u32, l: &mut [f32], r: &mut [f32], t: &HostTransport) -> FxCore {
    let mut core = FxCore::new(e, rate, tables());
    let v = values(e);
    let sizes = [1usize, 37, 512, 64, 300, 7, 1024];
    let mut at = 0;
    let mut k = 0;
    while at < l.len() {
        let n = sizes[k % sizes.len()].min(l.len() - at);
        core.process(&mut l[at..at + n], &mut r[at..at + n], &v, t);
        at += n;
        k += 1;
    }
    core
}

/// The engine's own effect over the 44.1 kHz mono input `x`, driven as the mixer drives it:
/// the controllers set before the first block, the meter index advanced by 23 a block, the
/// mixer update every 16 blocks from the first, the tick of a clock running at 120 BPM.
/// Returns the left and right output; for an insert both are the mono effect's output.
fn engine(e: Effect, x: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let t = tables();
    let v = values(e);
    let mut pcf = orb_engine::pcf::Pcf::new();
    let mut dist = orb_engine::dist::Distortion::new();
    let mut comp = orb_engine::comp::Compressor::new();
    let mut delay = orb_engine::delay::Delay::new(ProcessState::new());
    let n = e.controllers() as usize;
    for (c, &value) in v.iter().enumerate().take(n) {
        let (c, value) = (c as u8, value as u8);
        match e {
            Effect::Pcf => pcf.set_param(c, value),
            Effect::Distortion => dist.set_param(c, value),
            Effect::Compressor => comp.set_param(c, value),
            Effect::Delay => delay.set_param(c, value),
        }
    }
    let mut send = [GUARD; BLOCK];
    let mut sg = 0.0f32;
    let mut clock = 0.0f64;
    let mut mi = 0usize;
    let (mut ol, mut or) = (Vec::new(), Vec::new());
    for (b, chunk) in x.as_chunks::<BLOCK>().0.iter().enumerate() {
        clock += DEFAULT_TEMPO as f64 * TEMPO_STEP;
        mi = (mi + 23) & 63;
        let ctx = BlockContext {
            tables: &t,
            meter_index: mi,
            tempo: DEFAULT_TEMPO,
            tick: trunc(clock),
            stack_word: None,
        };
        if b % 16 == 0 {
            match e {
                Effect::Pcf => pcf.update(&ctx),
                Effect::Distortion => dist.update(&ctx),
                Effect::Compressor => comp.update(&ctx),
                // the mixer update: T[level] * T[send] + 1e-6 at level 127 (0x10012CCD)
                Effect::Delay => {
                    let lv = &t.level;
                    sg = (lv[127] as f64 * lv[v[5] as usize] as f64 + GUARD as f64) as f32;
                }
            }
        }
        let mut bus: Block = *chunk;
        match e {
            Effect::Pcf => pcf.process(&mut bus, &ctx),
            Effect::Distortion => dist.process(&mut bus, &ctx),
            Effect::Compressor => comp.process(&mut bus, &ctx),
            Effect::Delay => {
                // the mixer block: send += bus * sendGain (0x10013650), then the delay adds
                // its return into the master, here the dry input on both sides
                for (s, &y) in send.iter_mut().zip(bus.iter()) {
                    *s = (y as f64 * sg as f64 + *s as f64) as f32;
                }
                let (mut l, mut r) = (bus, bus);
                delay.process(&mut send, &mut l, &mut r, &ctx);
                ol.extend_from_slice(&l);
                or.extend_from_slice(&r);
                continue;
            }
        }
        ol.extend_from_slice(&bus);
        or.extend_from_slice(&bus);
    }
    (ol, or)
}

/// task-351 AC #2 and #3 at 44.1 kHz: a mono input (L = R) through each plugin gives, 64
/// frames late, the engine's effect output sample for sample (a subnormal flushed to zero,
/// [`flush`]): the inserts' on each side, the delay's dry input plus its return.
#[test]
fn a_mono_input_gives_the_engines_effect_at_44100() {
    const N: usize = 64 * 400;
    let x: Vec<f32> = (0..N as u64).map(|j| signal(j, 44_100)).collect();
    for e in EFFECTS {
        let (mut l, mut r) = (x.clone(), x.clone());
        let core = run(e, 44_100, &mut l, &mut r, &HostTransport::default());
        assert_eq!(core.latency(), 64);
        let (el, er) = engine(e, &x);
        assert!(
            l[..64].iter().all(|&y| y == 0.0),
            "{e:?}: the latency's frames"
        );
        let mut same = true;
        for j in 64..N {
            if l[j].to_bits() != flush(el[j - 64]).to_bits()
                || r[j].to_bits() != flush(er[j - 64]).to_bits()
            {
                panic!(
                    "{e:?}: frame {j}: plugin {} {}, engine {} {}",
                    l[j],
                    r[j],
                    el[j - 64],
                    er[j - 64]
                );
            }
            same &= l[j] == x[j - 64];
        }
        // the effect did something
        assert!(!same, "{e:?} left the input unchanged");
    }
}

/// The inserts run one copy per side: a stereo input gives on each side the mono effect of
/// that side.
#[test]
fn the_inserts_process_each_side_on_its_own() {
    const N: usize = 64 * 200;
    let xl: Vec<f32> = (0..N as u64).map(|j| signal(j, 44_100)).collect();
    let xr: Vec<f32> = (0..N as u64)
        .map(|j| -0.5 * signal(j + 999, 44_100))
        .collect();
    for e in [Effect::Pcf, Effect::Distortion, Effect::Compressor] {
        let (mut l, mut r) = (xl.clone(), xr.clone());
        run(e, 44_100, &mut l, &mut r, &HostTransport::default());
        let (el, _) = engine(e, &xl);
        let (er, _) = engine(e, &xr);
        for j in 64..N {
            assert_eq!(
                l[j].to_bits(),
                flush(el[j - 64]).to_bits(),
                "{e:?} left {j}"
            );
            assert_eq!(
                r[j].to_bits(),
                flush(er[j - 64]).to_bits(),
                "{e:?} right {j}"
            );
        }
    }
}

/// The delay passes the dry stereo input unchanged and adds the echoes of the mono mix
/// `(L + R) / 2`: with a silent right side, the echoes are those of half the left.
#[test]
fn the_delay_echoes_the_mono_mix_and_passes_the_dry_input() {
    const N: usize = 64 * 300;
    let x: Vec<f32> = (0..N as u64).map(|j| signal(j, 44_100)).collect();
    let (mut l, mut r) = (x.clone(), vec![0.0; N]);
    run(
        Effect::Delay,
        44_100,
        &mut l,
        &mut r,
        &HostTransport::default(),
    );
    let half: Vec<f32> = x.iter().map(|&a| ((a as f64 + 0.0) * 0.5) as f32).collect();
    // the engine's delay fed with the mix: its return is (output - dry) of a mono run
    let (ml, mr) = engine(Effect::Delay, &half);
    for j in 64..N {
        let ret_l = ml[j - 64] as f64 - half[j - 64] as f64;
        let ret_r = mr[j - 64] as f64 - half[j - 64] as f64;
        // the plugin's output is dry + return, each rounded once to f32
        assert!(
            (l[j] as f64 - (x[j - 64] as f64 + ret_l)).abs() < 1e-6,
            "left {j}"
        );
        assert!((r[j] as f64 - ret_r).abs() < 1e-6, "right {j}");
    }
    // off, the delay passes the input unchanged (64 frames late)
    let mut core = FxCore::new(Effect::Delay, 44_100, tables());
    let mut v = values(Effect::Delay);
    v[0] = 0;
    let (mut l, mut r) = (x.clone(), x.clone());
    core.process(&mut l, &mut r, &v, &HostTransport::default());
    assert_eq!(&l[64..], &x[..N - 64]);
    assert_eq!(&r[64..], &x[..N - 64]);
}

/// task-351 AC #4: the PCF's tick follows the host's position and the delay's time its tempo.
#[test]
fn the_clock_follows_the_hosts_position_and_tempo() {
    let mut core = FxCore::new(Effect::Pcf, 48_000, tables());
    let t = HostTransport {
        playing: true,
        tempo: Some(140.0),
        pos_beats: Some(4.0),
    };
    core.record(0, t);
    let s = core.sync();
    assert_eq!(s.tempo, 140_000);
    assert_eq!(s.host_tick, Some(4.0 * 192.0));
    // block 10 starts at host frame 640 * 48000 / 44100
    core.blocks = 10;
    let h = 640.0 * 48_000.0 / 44_100.0;
    let s = core.sync();
    let want = (4.0 + h * 140.0 / 60.0 / 48_000.0) * 192.0;
    assert!((s.host_tick.unwrap() - want).abs() < 1e-9);
    // stopped: no host tick, the clock runs on; no tempo: 120 BPM
    core.record(
        1000,
        HostTransport {
            playing: false,
            tempo: None,
            pos_beats: Some(8.0),
        },
    );
    core.blocks = 100;
    let s = core.sync();
    assert_eq!((s.tempo, s.host_tick), (DEFAULT_TEMPO, None));

    // the PCF's pattern position: a block at the host's tick t plays the step of
    // `trunc(t + one block)`, so a host that jumps moves the pattern with it
    let mut dsp = Dsp::new(Effect::Pcf, tables());
    let v = values(Effect::Pcf);
    let (mut l, mut r) = ([0.1f32; BLOCK], [0.1f32; BLOCK]);
    let s = BlockSync {
        tempo: 120_000,
        host_tick: Some(1000.0),
    };
    dsp.block(&mut l, &mut r, &v, s);
    assert_eq!(trunc(dsp.clock), trunc(1000.0 + 120_000.0 * TEMPO_STEP));
    let Unit::Pcf(u) = dsp.unit() else {
        unreachable!()
    };
    // wave 7's resolution gives the step from the tick
    let (len, res) = orb_engine::pcf::pattern(7);
    let q = orb_engine::pcf::quotient(trunc(dsp.clock), res).unwrap();
    assert_eq!(u[0].step, q % len as i32);

    // the delay's length follows the tempo: 3 sixteenths at 140 BPM
    let mut dsp = Dsp::new(Effect::Delay, tables());
    let v = values(Effect::Delay);
    let s = BlockSync {
        tempo: 140_000,
        host_tick: None,
    };
    dsp.block(&mut l, &mut r, &v, s);
    let Unit::Delay { delay, .. } = dsp.unit() else {
        unreachable!()
    };
    assert_eq!(delay.length, orb_engine::delay::length(140_000, 3, 1));
}

/// The engine's output at 44.1 kHz, `y`, band-limited and read at host rate `rate`, host frame
/// `j` taken `lat` frames late: a reference of the plugin's output at another rate, by a long
/// windowed sinc of its own (not the plugin's kernel).
fn reference_at(y: &[f32], rate: u32, j: usize, lat: usize) -> f64 {
    const W: i64 = 96;
    let pos = (j as f64 - lat as f64) * 44_100.0 / rate as f64;
    let base = pos.floor() as i64;
    let cut = 0.94 * (rate.min(44_100) as f64 / 44_100.0);
    let mut s = 0.0;
    let mut sum = 0.0;
    for k in base - W + 1..=base + W {
        let d = k as f64 - pos;
        let t = d / W as f64;
        let win = if t.abs() >= 1.0 {
            0.0
        } else {
            let a = std::f64::consts::PI * t;
            0.35875 + 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() + 0.01168 * (3.0 * a).cos()
        };
        let sinc = if d == 0.0 {
            1.0
        } else {
            let a = std::f64::consts::PI * cut * d;
            a.sin() / a
        };
        let w = cut * sinc * win;
        sum += w;
        if k >= 0 && (k as usize) < y.len() {
            s += w * y[k as usize] as f64;
        }
    }
    s / sum
}

/// At 48 kHz the plugin's output is the engine's effect of the same (band-limited) input,
/// within the resampling's error: the difference's RMS against the output's, per effect. The
/// tolerances are the values measured on 2026-12-01 (PCF -58.8 dB, delay -96.4, distortion
/// -52.4, compressor -135.1) with a margin of 3 to 15 dB; the distortion's harmonics above
/// 20 kHz are what the two rate conversions remove.
#[test]
fn at_48000_the_output_is_the_engines_effect_within_the_resampling() {
    const SECS: f64 = 0.6;
    let rate = 48_000u32;
    let n_host = (SECS * rate as f64) as usize;
    let n_eng = (SECS * 44_100.0) as usize / BLOCK * BLOCK;
    let xh: Vec<f32> = (0..n_host as u64).map(|j| signal_clean(j, rate)).collect();
    let xe: Vec<f32> = (0..n_eng as u64).map(|j| signal_clean(j, 44_100)).collect();
    for (e, tol_db) in [
        (Effect::Pcf, -55.0),
        (Effect::Delay, -90.0),
        (Effect::Distortion, -48.0),
        (Effect::Compressor, -120.0),
    ] {
        let (mut l, mut r) = (xh.clone(), xh.clone());
        let core = run(e, rate, &mut l, &mut r, &HostTransport::default());
        let lat = core.latency() as usize;
        let (el, _) = engine(e, &xe);
        let (mut d2, mut s2) = (0.0f64, 0.0f64);
        // skip the start (the effects' first blocks) and the end (the reference's window)
        let from = lat + 4000;
        let to = (n_eng as f64 * rate as f64 / 44_100.0) as usize - 400;
        for (j, &y) in l.iter().enumerate().take(to).skip(from) {
            let want = reference_at(&el, rate, j, lat);
            d2 += (y as f64 - want).powi(2);
            s2 += want * want;
        }
        let db = 10.0 * (d2 / s2).log10();
        eprintln!("{e:?} at 48 kHz: difference {db:.1} dB, latency {lat}");
        assert!(db < tol_db, "{e:?}: {db:.1} dB");
    }
}

/// [`signal`] without the noise (whose spectrum reaches the Nyquist frequency).
fn signal_clean(j: u64, rate: u32) -> f32 {
    let t = j as f64 / rate as f64;
    (0.35 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
        + 0.2 * (2.0 * std::f64::consts::PI * 1375.0 * t).sin()) as f32
}

/// The output does not depend on how the host splits its buffers, at 44.1 and 48 kHz.
#[test]
fn the_output_does_not_depend_on_the_call_sizes() {
    for rate in [44_100u32, 48_000] {
        let n = 20_000usize;
        let x: Vec<f32> = (0..n as u64).map(|j| signal(j, rate)).collect();
        for e in EFFECTS {
            let (mut a, mut b) = (x.clone(), x.clone());
            run(e, rate, &mut a, &mut b, &HostTransport::default());
            let mut core = FxCore::new(e, rate, tables());
            let (mut c, mut d) = (x.clone(), x.clone());
            core.process(&mut c, &mut d, &values(e), &HostTransport::default());
            assert_eq!(a, c, "{e:?} at {rate}");
            assert_eq!(b, d, "{e:?} at {rate}");
        }
    }
}
