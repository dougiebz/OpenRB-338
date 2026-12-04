---
id: TASK-351
title: 'Plugin: ReBirth''s effects as VST3 plugins (PCF, Distortion, Delay, Compressor)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-01T11:45:00Z'
updated_date: '2026-12-02T12:35:00Z'
labels:
  - player
  - ui
  - docs
dependencies:
  - TASK-356
references:
  - crates/orb-plugin/src/lib.rs
  - docs/plugin.md
priority: low
type: feature
ordinal: 319700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-01) wants ReBirth's effects usable on their own in a DAW, so a user can put other effects in the middle of ReBirth's chain. For example: the instrument's 303-1 output (its inserts off in the instrument), then a DAW EQ, then OpenRB-338 PCF, then OpenRB-338 Delay. A Reddit comment asked for per-machine outputs with the effects kept. The outputs already exist (task-256, task-300, docs/plugin.md 13), but taking a channel out of the Mix loses the shared delay and the master compressor.

Not scheduled: the user asked to file this without planning it in a milestone.

What (the user's design, 2026-12-01):
- Four VST3 effect plugins: OpenRB-338 PCF, OpenRB-338 Distortion, OpenRB-338 Delay, OpenRB-338 Compressor.
- They ship in the same OpenRB-338.vst3 bundle as the instrument: nice-plug's nice_export_vst3! takes several plugin types (nice-plug 0.4.2 src/wrapper/vst3.rs:67). One build, one install.
- Each needs its own unique class id and its own parameter ids. Once released, these follow the plugin-state rule: released states and parameter ids must keep loading.
- The effects' DSP is the engine's own (orb-engine), run at 44.1 kHz through the plugin's existing resampler at other host rates.
- Stereo handling:
  - PCF, Distortion and Compressor: apply separately on each side (two independent copies, one per side). On a mono input (L = R, as the instrument's per-device outputs carry) each side equals ReBirth's mono effect.
  - Delay: mix to mono for the delay, as ReBirth's send bus is mono. The dry stereo input passes through unchanged; the mono mix of the input, scaled by a send control, feeds the delay; the echoes are panned by the delay's pan and added to the output. Decide the mono mix ((L+R)/2 or L+R) so that a mono input reproduces ReBirth's send.
- Host sync: the PCF's 55 rhythms and the delay's time in steps follow the host's tempo and position, as the instrument's host sync does (docs/plugin.md).
- Editor: each plugin shows its own panel, the effect's section of the ReBirth panel (orb-ui-art), with a menu bar holding Help > About (the instrument's About content, naming the effect plugin).
- Docs (docs/plugin.md and the user-facing plugin docs): how to rebuild ReBirth's chain with them, so it sounds the same.
  - The inserts' order on a channel is distortion, PCF, compressor.
  - Pan the dry signal before the Delay, since in ReBirth the echoes follow the delay's pan, not the channel's.
  - Put the Compressor on the DAW's master bus to stand in for ReBirth's master compressor.
  - Known, inaudible differences: the level and pan curves are the DAW's; the PCF's 64-frame block clock may be offset by up to 63 frames from the instrument's; the parameter-change timing; resampling at other rates.

Context from the 2026-12-01 discussion: VST effects with several independent ins and outs in one instance are rare and poorly supported by DAWs (Ableton gives an effect only its main input and a sidechain), so it's one effect per plugin and the DAW's chain orders them.

A REAPER comparison (the user's addition, 2026-12-01):
- Test songs: one or more short .rbs songs, committed as test inputs, that exercise the effects and the mixer:
  - the distortion, the PCF and the compressor on different channels, including the master compressor;
  - the delay with sends from several channels and a delay pan different from the channel pans;
  - channel levels and pans, the master level;
  - song-track changes of these during the song.
- A new script in tools/ converts such a song into a REAPER project that rebuilds ReBirth's mixer in the DAW:
  - The instrument (the OpenRB-338 VSTi) plays the song, with every insert and the delay off inside it and every channel taken out of the Mix (Options > Output Routing).
  - Its four per-device outputs (303-1, 303-2, 808, 909) go to four tracks.
  - On those tracks, the effect plugins sit in ReBirth's order, with the song's settings and its song-track changes as REAPER automation. The channel level and pan go on the DAW faders and pans, the delay is fed after a pan as the docs say, and the master compressor and level go on the master track.
  - Document what the script can't reproduce, if anything.
- A REAPER test in the style of the existing opt-in one (ORB_REAPER, docs/plugin.md 7.1): it renders the generated project headless and compares it with orb render of the same song, reporting the difference (peak and RMS of the difference, per bar). It skips when ORB_REAPER is not set. Its pass threshold is set from the measured result and recorded in the task.
- The user's listening check: the user opens the generated projects in REAPER, plays them against the .rbs played directly, and reports any audible difference. The task is Done only after that check.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 OpenRB-338 PCF, OpenRB-338 Distortion, OpenRB-338 Delay and OpenRB-338 Compressor load in a DAW from the same OpenRB-338.vst3 bundle as the instrument, each with its own class id and parameters, and pass the plugin validators in CI
- [x] #2 PCF, Distortion and Compressor process each side separately; on a mono input (L = R) each side matches the engine's effect sample for sample (test)
- [x] #3 The Delay is a send effect: it outputs only the echoes of a mono mix of its input (no dry signal), fed at the send gain of a channel whose DELAY knob is at full and panned by the delay's pan; on a mono input it matches the engine's delay return (test)
- [x] #4 The PCF and the Delay follow the host's tempo and position
- [x] #5 Each plugin's editor shows its effect's panel section with a menu bar whose Help menu has About
- [x] #6 docs/plugin.md and the user-facing plugin docs describe the plugins and how to rebuild ReBirth's chain with them
- [x] #7 cargo test --workspace, clippy and nightly fmt pass
- [x] #8 Test .rbs songs exercising the distortion, PCF, compressors, delay (several sends, its own pan), levels, pans and song-track changes are committed; a tools/ script turns a song into a REAPER project with the instrument's four per-device outputs (inserts and delay off inside it) routed through the effect plugins, faders, pans and master as the docs describe
- [x] #9 An opt-in REAPER test (skips without ORB_REAPER) renders the generated projects and compares them with orb render, per bar, within a threshold recorded in the task
- [x] #10 The user listens to the generated projects in REAPER against the .rbs songs played directly and reports no audible difference (the supervisor records the user's verdict)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. orb-plugin `fx` module: one process core for the four effects. The engine's own objects (orb_engine::dist::Distortion, pcf::Pcf, comp::Compressor, delay::Delay) run in 64-frame blocks at 44.1 kHz with a BlockContext per block; input FIFO and output one block later (latency 64 at 44.1 kHz); at another host rate the input is resampled to 44.1 kHz and the output back with the existing windowed-sinc kernel (resample.rs generalized to an f32 stream converter, the instrument's Resampler unchanged). Parameters are snapshotted at each block's first frame (an event reaches the first block that starts at or after it, as the instrument). At activation 256 silent blocks settle the gains (as the instrument's settle).
2. PCF, Distortion, Compressor: two engine objects, one per side. Delay: the mono mix (L+R)/2 times the send gain f32(T[send] + 1e-6) on top of the 1e-6 guard feeds the engine's Delay::process with the dry L/R as its master buses, so the dry passes and the echoes are added as ReBirth adds them into the master. The mono mix is (L+R)/2: L = R = x gives x.
3. Host sync: per call the host transport (playing, tempo, position); block m's tick is trunc(host tick at its host frame + tempo*TEMPO_STEP) as the instrument's song position; free-running at the tempo when the host is stopped or reports no position; the tempo (BPM*1000) is the host's, 120 BPM when none.
4. Four nice-plug plugins in the one bundle (nice_export_vst3!(OrbPlugin, ...) with the instrument first), each with a fresh uuidgen class id, category Fx, stereo in/out, fresh parameter ids; names "OpenRB-338 PCF" etc. The instrument's class id, parameters and state stay as they are.
5. Editor: orb-ui gets a section view: the modern skin painted with only the effect's section, the panel model (Panel) and the controller's knob/fader/switch/arrow gestures shared with the instrument (refactored to free functions), a menu bar with Help > About (the About window parameterized by the plugin's name).
6. Tests: per side equal to the engine object fed the same blocks; a mono input equal to the instrument's insert (an in-process instrument's tap with the insert on vs the effect plugin on the tap with it off); the Delay vs the engine's delay return; host sync of the tick and the tempo; exports.rs: five classes, ids, buses; no_alloc; the parameter list per effect; the resampled path.
7. Test songs (tests/songs/fx_chain, built with tools/rbs.py from specs): distortion, PCF, channel and master compressor on different channels, the delay with several sends and its own pan, levels, pans, master level, song-track changes.
8. A tools/ script: a song to a REAPER project (the instrument with its inserts and delay off and every channel out of the Mix, its four device outputs to tracks with Distortion, PCF, Compressor, the level and pan on the track's fader and pan, the Delay on a folder track after the pan, the master Compressor and level on the master; song-track changes as automation). The project writer is Rust (shared with the test); the script runs it.
9. The opt-in REAPER test (ORB_REAPER): renders the generated projects, compares with orb render per bar (peak and RMS of the difference); the threshold from the measurement, recorded in the notes.
10. docs/plugin.md (a new section), the user-facing plugin docs; pluginval locally on the bundle; fmt, clippy, cargo test --workspace.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-aab0048e490061cab (reset to main d80fe37).

Process core (crates/orb-plugin/src/fx.rs): the engine objects (pcf::Pcf, dist::Distortion, comp::Compressor x2 per side; delay::Delay with its own ProcessState line, reset at construction) in 64-frame blocks, BlockContext per block (meter index +23 per block, slot 16 every 16 blocks, stack_word None: the plugin's waves 0..54 never read it). Latency 64 at 44.1 kHz; other rates through resample::Converter (new, the instrument's kernel: weights(), cutoff 0.94, W = 32 or wider) both ways, latency = ceil(W_in + (64 + W_out) * rate / 44100). Classes: PCF 238D10FE-0A19-4FC5-9BDE-6FECB058E8A4, Distortion B74DC5A5-C4F0-4F26-8EC1-1FDB752D3AD6, Delay B5B482F7-A4B1-4F4E-9561-79A3C095B9BB, Compressor 5FE1B047-8B78-4226-9551-C07EC4712353 (uuidgen 2026-12-02).
Delay mono mix: (L+R)/2 in f64; the send bus f32(m * g + s) on the 1e-6 the delay leaves, g = f32(T[send] + 1e-6) (the mixer update's T[lev]*T[send] + 1e-6 at level 127, 0x10012CCD); Delay::process adds the echoes into the dry L, R exactly as into the master. L = R = x gives m = x exactly, so the send bus is ReBirth's for a channel at level 127.
Settle finding (failed hypotheses first): the PCF plugin against the instrument's PCF insert on the same 808 output (pcf_lp_wave0) differed from frame 128 to 75325 (worst 0.1005, then bit-identical). Not the tick (the instrument's ticks per block printed: block 0 tick 0, block 1 tick 1, block 2 tick 1, block 3 tick 2: trunc(host tick + tempo*TEMPO_STEP) as the plugin's), not a 64-frame shift of the transport (shift 0: 0.497, 128: 3.12), not a trigger at the play start (settle at step 1: 3.18). A reference PCF (fresh object, N silent blocks at tick 0, then the dry blocks) scanned over N = 0..260 matched exactly only at N = 250: the instrument's PCF runs from block 6 of its 256-block settle (the first mixer update routes the inserts, docs/plugin.md section 4), and the cutoff smoother and the step-0 envelope (wave 0, decay 64) are still moving after 250 blocks. So the plugin settles 9088 blocks (orb render's default --idle-blocks, as an export's idle), where they have converged; the AC 2 test lets the instrument's host stay stopped for 3 s first, and then the plugin is bit-identical to the instrument's insert over the whole render (distortion dist_a100_s64 303-1, PCF pcf_lp_wave0 808, PCF pcf_bp_freq10_res100 303-1 with wave 10, compressor comp_ch_808). The diag PCF songs' wave 64 is outside the plugin's 0..54 (it reads past the 55 patterns), so those cases use waves 0 and 10.
Tests (cargo test -p orb-plugin --test fx, 6 pass): each_side_is_its_own_engine_object, a_mono_input_is_the_instruments_insert, the_delay_adds_the_echoes_of_the_mono_mix (bit-exact against an engine Delay fed the same send bus; an impulse's first echo 16537 frames after it at 120 BPM, 3 sixteenths; pan 0 louder left, 127 right), the_pcf_and_the_delay_follow_the_host (a bar later identical, a beat later not; the delay at 140 BPM 14175 frames), another_rate_is_resampled_with_its_latency (48, 96, 22.05 kHz, effect off: a 440 Hz sine out = in delayed by the latency within 0.03), the_parameters_are_the_list (tests/fx_param_ids.txt).
orb-ui: controller.rs's control, knob, fader and repeat gestures became free functions on a Panel (control_input, Aux) shared by the App and the new fx_view::FxView; about.rs's window became about::window(ctx, id, name, t); backdrop::paint_section.

2026-12-02, pluginval and REAPER:
- scripts/validate-plugin.sh on the fresh bundle: pluginval found 5 plugins (the instrument, PCF, Distortion, Delay, Compressor), all passed ("SUCCESS", exit 0).
- The existing REAPER test (task-244) failed after the effects were added: its cache check required exactly one OpenRB line. REAPER 7.86 now lists the file as a shell line `OpenRB_338.vst3=...,0,<SHELL>` plus one line per class `OpenRB_338.vst3<ID=...,ID{CLASSID,NAME`. REAPER ids: instrument 1476801187 (unchanged), PCF 1181073566, Distortion 1675620853, Delay 1515124828, Compressor 1564896438. The check now wants 1 shell line + 5 classes and the instrument's id/class id; render() became render_project() (any project text). The suite passes (4/4, then 6/6 with the new tests).

REAPER project generator (tests/reaper/chain.rs, examples/reaper_chain.rs, tools/reaper_chain.py):
- Measured REAPER 7.86 pan laws (zz_pan_law experiment, removed; stem fit against the engine's tap of the device, volume 0.5): PANMODE 3 (default) and 5 with PANLAW 1: pan -0.5 gives L 1.2304 R 0.5097 (near side boosted, 1.188 at 0.75, 1.160 at 0.25, 1 at hard); PANMODE 6 (dual pan) ignores the pan of a 2-channel track (1, 1); PANMODE 0 (REAPER 3.x balance): near side 1, far side exactly 1 - |pan| (0.25/0.5/0.75/0.9 to 1e-7). The generator uses PANMODE 0, PANLAW 1.
- Failed first version: PANMODE 3 with linear-law decomposition gave master per-bar RMS 0.04 to 0.15.
- Envelopes (measured): VOLENV2 multiplies the fader (909 got 0.2562^2 = 0.0656 with both set); PANENV2 adds to the fader's pan and its points hold the pan negated (an envelope of -p plus a fader of p gave L = R). So under an envelope the fader is 1 and 0, and pan points are negated. PARMENV for the effect parameters: `<PARMENV index:vst3_param_id 0 1 default_norm`, normalized value (v - min)/(max - min), square points; works (the stems equal the engine's taps to 1e-6 after each change: PCF frequency and wave, distortion amount, delay pan/steps/mode/feedback).
- The channel gains glide in ReBirth (0x100136B7, old*0.93 + target*0.07 per block, ramped across the block, a step every 2 frames): the generator reads ChannelState gain_l/gain_r at each block's start and writes linear volume/pan points at every block that is not inside a constant run. fx_inserts bar 4 (303-2 level 110 -> 80, 909 pan 70 -> 100) went from peak 0.087 (square points at the targets) to peak 0.00008, RMS 0.00002. The master gain (constant per block, 0x100138AE) is square points.
- Reference alignment: against orb render at the default 9088 idle blocks the 303s are at another phase (best lag 268 frames, RMS 0.04); with --idle-blocks 256 (the instrument's core::SETTLE_BLOCKS) every device stem is at lag 0 and equal to the engine's tap x gains to 1e-6. The test's reference is orb render --idle-blocks 256 (chain::IDLE_BLOCKS).

The opt-in test reaper_rebuilds_the_mixer_and_effects (ORB_REAPER=/Applications/REAPER.app/Contents/MacOS/REAPER cargo test -p orb-plugin --test reaper reaper_rebuilds -- --nocapture), REAPER 7.86 macOS arm64, master minus orb render --idle-blocks 256, per bar (peak / RMS):
- fx_inserts: 0.12521/0.006104, 0.03975/0.001646, 0.25359/0.003971, 0.00008/0.000018
- fx_delay: 0.00536/0.000388, 0.00576/0.000479, 0.00508/0.000435, 0.00587/0.000512
- fx_master_comp: 0.11930/0.007336, 0.11015/0.007062, 0.08217/0.003580, 0.01176/0.000499
Where each comes from (stem vs engine tap x ramped gains, per block):
- fx_inserts bar 1: the 303-2 PCF from block 5 on, peak 0.129: the plugin's PCF settled 9088 blocks, the instrument's 250 (known; ~1.7 s).
- fx_inserts bar 3: block 2758 (4.003 s, the bar's start, where the distortion shape and the compressor threshold change): 303-1 peak 0.182, 808 peak 0.100; the effects' 16-block update phase differs from the mixer counter's (known).
- fx_master_comp bars 1-3: the master compressor, stereo-linked in ReBirth, per side in the plugin; bar 4 (the compressor moved to the 909) drops to 0.0005. Filed as task-356 (Decide).
- fx_delay: send after the pan + four delay lines, RMS <= 0.0005.
Threshold chosen: every bar RMS <= 0.01 and peak <= 0.3 (CHAIN_RMS, CHAIN_PEAK in tests/reaper.rs). The largest measured: RMS 0.0073 (fx_master_comp bar 1), peak 0.2536 (fx_inserts bar 3). A broken chain (REAPER's default pan law) measured RMS 0.04 to 0.15.
- The generated projects: target/reaper_chain/{fx_inserts,fx_delay,fx_master_comp}.RPP, from `tools/reaper_chain.py tests/songs/fx_chain/songs/*.rbs` (add --stems for the device stems).
- Always-run test the_chain_projects_are_made: the projects build (9 tracks, the inserts in ReBirth's order, 5 compressors, PANMODE 0) and volume_pan gives the sides back.

2026-12-02, review round (the supervisor's message after 1fd6332): task-356 decided, resizable editors, and a bug from the user's hand check. Amended into the one commit.

1. Stereo Link (task-356, the user's decision of 2026-12-02: option B).
- New host parameter comp.link ("Compressor Stereo Link", 0..1, stepped, default 0; controller LINK = 0x81, the plugin's own like SEND), set by the Compressor editor's Options > Stereo Link (checkbox, tooltip: "On: one detector over both sides and one gain for both, as ReBirth's master compressor; for the master bus. Off: each side on its own, as a channel insert."). On: FxCore runs u[0].process_stereo(l, r) (orb-engine Compressor::process_stereo, the master compressor 0x10013883); the right object stays updated for the link going off.
- tests/fx.rs the_linked_compressor_is_the_master_compressor: on a stereo input whose sides differ (a loud L, a 0.2x R), the plugin equals one engine Compressor run by process_stereo (settle, update every 16 blocks, meter index +23) bit for bit on both sides, and the per-side mode differs. a_mono_input_is_the_instruments_insert still passes (link off by default). With comp.on 0 both modes are an exact pass-through (probe, max diff 0).
- The REAPER generator sets comp.link 1 on the master's Compressor (chain.rs fx_values). fx_master_comp per bar (peak / RMS), solo run: 0.00003/0.000018, 0.00003/0.000018, 0.04839/0.001738, 0.00053/0.000019 (before: 0.1193/0.0073, 0.1102/0.0071, 0.0822/0.0036, 0.0118/0.0005). Bar 3 is the threshold change there (the 16-block update phase). fx_inserts and fx_delay unchanged (largest: fx_inserts bar 1 RMS 0.0061, bar 3 peak 0.2536). Threshold kept: RMS 0.01, peak 0.3.
- Found while measuring: three REAPER renders at once (the tests in parallel) changed some bars (fx_delay bar 1 peak 0.0119 instead of 0.00536, fx_master_comp bar 3 0.0554/0.00199 instead of 0.0484/0.00174); a render alone repeats exactly (run twice). Recorded in docs/plugin.md 14.3. The parallel tests also collided in `cargo xtask bundle` (bundles() ran once per test); bundles() now builds once per process (OnceLock).

2. Resizable effect editors (the user's request of 2026-12-02).
- FxEditor is now an Editor of its own (fx_editor.rs) on the instrument's machinery: OrbHandle (given a per-plugin minimum, adjust_logical_min), HostRoute for the grip's resize request, ResizeHint RESIZABLE with the minimum, the size kept in the state (FxParams serialize_fields/deserialize_fields, key editor_size "[w,h]") and the editor opening at it (at least the minimum).
- orb-ui fx_view: the section letterboxed in any window (as before), the instrument's grip (embed::corner_rect, paint_grip) on the section's bottom right asking for fit_size(k), k = k0 * max(ratio across, ratio down) of the drag; min_size = section at MIN_SCALE 2 + margins, at least MIN_W x MIN_H = 480 x 280 (the About window: 450 x 206 content + frame + title, under the 22-point menu bar).
- Sizes (points): default (section at 3x, at least the minimum) PCF 480x387, Distortion 480x280 (its 3x fit is 249 high), Delay 480x333, Compressor 480x333; minimum 480x280 for all four (each section at 2x fits: PCF 196x276, Distortion 196x184, Delay/Compressor 196x240).
- tests/fx_editor.rs (headless egui): the sizes; the grip (down by half the section asks fit_size(k0*1.5), the section then fills the new window's height; far inwards asks the minimum); the size in the state (round trip, a smaller saved size opens at the minimum); Options > Stereo Link clicked on and off sets comp.link 1 then 0 through the host, and the other effects have no Options menu.

3. The user's hand check: "OpenRB-338 PCF has no audible effect at all" (1fd6332's bundle, REAPER at 48 kHz, 512-frame blocks). Project ~/Documents/REAPER Media/pcf_not_running.RPP (the user's), worked on a scratch copy only.
- Headless renders of the user's project copy (render settings and SAMPLERATE forced, nothing else changed), master, PCF on vs bypassed: 44.1 kHz on rms 0.137 / bypassed 0.161, max diff 1.43; 48 kHz on 0.130 / 0.161, max diff 1.28; per 0.25 s windows the PCF takes windows from 0.096 to 0.003 RMS (its wave-24 rhythm with frequency 0). The same with REAPER's 1x online render (RENDER_1X 1), and with a copy of the installed 1fd6332 bundle (~/Library/Audio/Plug-Ins/VST3, the only OpenRB-338 bundle on the machine, version string dev-1fd6332). An open PCF editor sets no parameter (headless probe, 20 frames, no host call). So "no effect at all" was not reproduced: in every headless render the PCF is strongly audible.
- Root cause found on the way (a real bug at any rate but 44.1 kHz): FxCore::process takes `self.conv` out (`self.conv.take()`) while it runs the engine frames, and FxCore::host_frame read `self.conv` to convert an engine frame to a host frame, found None and returned the engine frame. So at 48 kHz each block's host position, and the PCF's tick, ran at 44100/48000 of the host's: block ticks 0.512 per block against 0.557 (trace: block 39 at tick 20 against 22), 8.1% slow, about 80 ms behind the beat after 1 s, the PCF's rhythm drifting off the 303's notes. The delay uses the tempo only; the distortion and compressor no position. Fix: the converter's delay kept in its own field (FxCore::in_half), host_frame uses it.
- Evidence: in-process, the PCF with frequency 0, amount 127, decay 127: its change from dry at 48 kHz 0.983 against 0.878 at 44.1 kHz, 50 ms loudness correlation between the rates 0.26 before the fix, 0.997 after (defaults: 0.91 -> 1.000). The REAPER renders showed the same split before the fix (pcf_moved change 0.983 at 48 kHz, 0.878 at 44.1).
- Whether this drift is all the user heard is not known: with it the PCF still changes the sound strongly in a render. To check with the fixed bundle; if the PCF is still silent live, an ORB_PLUGIN_LOG log of the session (activation lines name the rate and the library) is the next step.
- New tests: tests/fx.rs another_rate_runs_the_effect_as_44_1_khz (each effect at 48 kHz: calls of 1, 333, 512, 4096 frames bit-identical to calls of 64; the change from dry within 15% of 44.1 kHz's; the 50 ms loudness correlated above 0.95 with 44.1 kHz's; not the dry input; it fails on the old code at 0.26). tests/reaper.rs reaper_runs_the_effects_at_each_rate (opt-in): at 44.1 and 48 kHz, a saw WAV item through each plugin (PCF default and moved, Distortion, Delay, Compressor, Compressor linked): REAPER's render, latency compensated (REAPER's frame j = the plugin's j + latency: 64 at 44.1 kHz, 140 at 48 kHz), equals the in-process process side with REAPER's 512-frame calls and rolling transport bit for bit (max diff 0), the change from dry 0.104 to 0.985, and the 48 kHz loudness follows 44.1 kHz's (correlation 0.9972 to 1.0000).

2026-12-02, the user's check of 728412e (installed, REAPER 7.86 at 48 kHz on macOS), relayed by the supervisor:
- The PCF fix is confirmed. The user's symptom was not silence: the PCF did not advance its steps, so its pattern's changes never applied (the 8.1% slow clock at 48 kHz drifted the steps off the host's position). Criterion 10 passed: the user listened to the generated REAPER projects against the .rbs songs and says they "still sound right", with no audible difference (2026-12-02, relayed by the supervisor).

Round 3 (resizing, placement, image cache), amended into the one commit:

1. Resizing slow and half painted (the user's screenshot: during a resize only the PCF's LEDs, display, buttons and fader caps were drawn on the desk).
- Root cause: FxView did not use the instrument's resize mechanism (task-179). Each resize step asked for every part at a new pixel size, so every part was rasterized again (the big section background slowest), drawn as blank placeholders until then; and FxView flushed the rasterization at the start of the next frame, so a settled size still showed one frame of placeholders.
- Fix: the instrument's tracking moved into a shared orb_ui::app::ResizeTrack (App::track_resize now calls it; the logic is unchanged), used by FxView too: while the scale changes, parts missing at the new size are drawn from their old textures, scaled; 0.3 s after the last change the new size is rasterized and replaces them. FxView flushes the part textures at the end of its frame, as the App does.
- Headless frame times (tests/frame_time.rs, release, ppp 2), before (728412e, the same harness) -> after:
  - PCF, resize frames: median 27.5 ms, mean 31.1, max 87.8 -> 0.03 / 0.03 / 0.03 ms.
  - PCF steady: 0.03 / 0.05 -> 0.03 / 0.06.
  - Instrument steady (median / mean): 0.38 / 0.95 -> 0.35 / 1.00.
  - Instrument resize: 0.52 / 1.61 (max 12.6) -> 0.46 / 0.74 (max 7.4).
  - The frame after a resize settles, max: instrument 67 -> 101 ms, PCF 29 -> 15 ms (the one rasterization at the new size; it varies run to run).

2. Placed wrong when small (the user's screenshot: REAPER's FX window smaller than the editor, the section off to the right and cut off).
- Root cause: the effect editors' minimum (480 x 280, for the About window) was larger than the plugin area REAPER kept. REAPER keeps its FX window's plugin area at the user's size and sets the editor to the answer of checkSizeConstraint (OrbHandle::adjust_size raised it to the minimum), so the larger view was cropped and its centered section with it (task-234 saw the same in REAPER with a larger answer).
- Fix: the effect editors' minimum is 120 x 120 (the menu bar's items; the grip asks half the section's size at least); the default stays the 3x fit at least 480 x 280 (About fits); in a small window the desk margin shrinks to 6% of the smaller side. tests/fx_editor.rs the_section_fits_any_window: at 120x120, 150x130, 232x300, 300x800, 1000x200 and 480x387 the section is inside the area under the menu bar, centered both ways, and as large as fits.
- Checked by eye in REAPER 7.86 (a scratch REAPER: open -n, -newinst, its own -cfgfile under target/reaper/eye; only its windows captured, screencapture -l with its window ids; killed by its configuration path; the user's REAPER untouched). Projects with the editor's saved size 140x140, 232x200 (Distortion), 232x300 and 700x800: REAPER sized its FX window around the editor, and the section was whole, scaled and centered under the menu bar each time. A drag of REAPER's window by hand could not be scripted (System Events: osascript is not allowed assistive access), so the user's exact shrink was not replayed. Repro for the user: open an effect's FX window, drag its corner smaller than 480 points wide, and the section shrinks and stays centered.
- The instrument has the same cropping below its minimum, 536 x 485 (task-297: every non-resizable window fits). Not changed; filed as task-357 (Decide, recommendation: lower it and letterbox the panel).

3. Faster rendering through cached images, for both, and fast reopen (the user's addition and correction of 2026-12-02).
- orb_ui::app's process-wide RasterCache: the rasterized part bitmaps on the CPU (a new window's GPU context cannot use an old window's textures), shared by every editor and instance in the process, keyed by the SVG and the pixel size. Only the sizes drawn are kept: when a new size of an SVG is rasterized, its sizes not drawn for 0.25 s (RASTER_KEEP_S) are dropped (the old scale's once a resize settles). A strict one size per SVG was tried first and failed: knob_gray_pointer.svg is drawn at two sizes in the instrument's panel (48x50 and 76x80), and the reopen's first frame missed one. Previews (PREVIEW_DENSITY, the first open) are not kept. A window's first frame (which draws no part, task-179) draws the parts the cache has.
- Open to the first fully painted frame (every textured mesh a real image, as many as settled), headless, before (728412e) -> after:
  - Instrument (427 images): first open 135 ms (2 frames), again 87 ms (2 frames) -> first open 84 ms (2 frames), again 2.7 ms (1 frame).
  - PCF (18): 69 / 62 ms, 2 frames -> 14 ms (2 frames) / 2.2 ms (1 frame).
  - Distortion (8): 712 / 636 ms -> 213 ms / 1.9 ms, 1 frame.
  - Delay (13): 117 / 123 ms -> 181 ms / 2.0 ms, 1 frame.
  - Compressor (11): 65 / 102 ms -> 201 ms / 1.3 ms, 1 frame.
  - The cold numbers vary with what else rasterizes (the previous window's background threads). The process kept 111 images, 11.2 MB, after all five were opened at their default sizes.
- A switch between two effects in REAPER's FX chain list closes one editor and opens the other: a reopen, about 2 ms and one frame for an effect seen before in the process. Not timed in REAPER itself (no scripted clicks, as above).
- Measurement pitfalls found: the harness first set ctx.set_pixels_per_point(2) on top of the native density, which made egui's first pass lay out at the wrong size; it now gives the density and size in the viewport info as egui-baseview does (window.rs). The two ignored tests share the process cache when run together, so each is run alone.
- The instrument's look is unchanged: editor_preview --screenshot at 656x532 and 1100x532, before (728412e) and after, byte for byte identical.

Round 3 checks, on the code of the commit and the bundle built from it:
- cargo test --workspace --no-fail-fast: 1344 passed, 0 failed, 8 ignored.
- clippy -D warnings, nightly fmt --check, and the wasm32 check of orb-ui's library: clean.
- scripts/validate-plugin.sh: pluginval passed.
- ORB_REAPER=/Applications/REAPER.app/Contents/MacOS/REAPER cargo test -p orb-plugin --test reaper -- --test-threads 1: 7 passed. The loudness correlations at 48 kHz against 44.1 kHz: pcf_default 1.0000, pcf_moved 0.9972, dist 1.0000, delay 1.0000, comp 0.9985, comp_linked 0.9974.

Main had not moved (merge base 1f4b37e), so there was nothing to rebase. After the commit, the bundle was rebuilt from the clean tree (version dev-<sha>, no -dirty) and the projects were regenerated.

Round 4, 2026-12-02: the user's check of 8d509e2 (installed; REAPER 7.86, macOS, Retina), relayed by the supervisor.

The report: a screen recording, ~/Documents/weird_resize.mp4 (the user's, read only; the supervisor's frames were in $TMPDIR, the agent's scratchpad, wr/). The Delay editor in REAPER's FX window was dragged from small to large. During the drag the panel looked sharp; after the release it showed blurred, low-res images for about a second, then it was sharp again.

Evidence:
- In the contact sheet, row 3 shows the panel sharp at the release, then blurred for 3 frames at 4 fps, then sharp.
- A crop of hi_052.png (during the blurred phase) shows the section's noise texture in blocks of about 7 screen pixels per panel pixel. That is a PREVIEW_DENSITY 1.0 image: one pixel per panel pixel, drawn at 3x on a 2x screen.

Root cause:
- When the size settled, the frame rasterized every part at its new size through flush_threads. With more than PREVIEW_MIN_PARTS (8) parts pending at once (the Delay has 13), flush_threads took the first-open preview path: previews at 1 pixel per panel pixel first, then the full size on a background thread about a second later. The previews replaced the sharp old images that had been drawn scaled during the drag.
- The comment in flush_threads named "the end of a resize" as a preview case, so the instrument, with 427 parts, did the same.
- It was not any of the supervisor's candidates: the host's last size does not start a new resize, the cache does not drop the size drawn, and the pixel density does not change.
- REAPER's window edge and the grip take the same path. Both reach the editor as a new window size: the grip asks the host through HostRoute, and the host then sets the size. ResizeTrack sees only the scale.

Fix (orb_ui::app, shared by the instrument and the effects):
- For BEHIND_S (2 s) after a resize settles (not for a screenshot, and not on the web page), a part missing at its size is drawn from its texture at the old size (PartTextures::last_size, as during the drag).
- Its exact size goes to PartTextures::behind. flush_behind rasterizes it on a background thread into the process cache (RasterCache); a static set of keys in flight keeps a size from being queued twice. When done it calls request_repaint, and the next frame uploads the image from the cache (the cached_raster path in part_texture).
- So the panel goes from the old images to the exact ones, with no preview and no placeholder in between.
- First opens keep their previews.

Test: tests/frame_time.rs a_host_resize_never_draws_coarser_after_it_stops (not ignored).
- For the Delay and the instrument, it opens the editor at a size no other test draws, settles it, drives 40 growing sizes one frame each (as setSize/onSize from a host's drag), then frames at the end size.
- After the stop: the drawn pixels (each textured mesh's texture capped at the pixels the mesh covers) never drop by more than 0.5% from frame to frame, no mesh is a placeholder, and the end has more pixels than the stop.
- With the fix disabled (BEHIND_S = -1) it fails as the recording shows: "Delay: frame 17 after the stop draws coarser images" (17 frames is the 0.3 s settle).
- With the fix it passed 40 runs in a row.

Failed metrics on the way, kept out of the test:
- The sum over distinct textures dropped when two parts of one SVG and size came to share a texture.
- An uncapped per-mesh sum dropped when a knob first drew the larger of its two sizes (107x112, the SVG's latest) and then its exact 67x70.
- A cap at the mesh's pixels + 1 still dropped by a few hundred pixels for the same reason.
- A part's exact size changed by one row between two frames (1023x322 to 1023x321): this is the 0.5% tolerance.

Numbers after the fix (headless, release, ppp 2):
- The frame after the resize settles, max: PCF 0.27 ms (was 15), instrument 70 ms (was 101).
- Steady: instrument 0.33 / 0.63 ms (median / mean), PCF 0.03 ms.
- Resize: instrument 0.44 / 0.44 ms, PCF 0.03 ms.
- Open: instrument 52 ms first, 2.2 ms again; PCF 8.5 / 0.8; Distortion 203 / 0.7; Delay 159 / 0.8; Compressor 161 / 0.8 ms. Every reopen is complete in one frame.
- Documented in docs/plugin.md 14.1, "No blurred frame after a resize".

Instrument in REAPER:
- The shared path covers both its window edge and its grip.
- A hand drag was not replayed in REAPER: System Events has no accessibility permission for the agent. The test drives the instrument's editor through the same sequence of sizes.

Round 4 checks, on the code of the commit and the bundle built from it:
- cargo test --workspace --no-fail-fast: 1345 passed, 0 failed, 8 ignored.
- clippy -D warnings, nightly fmt --check and orb-ui's wasm32 lib check: clean.
- pluginval: passed.
- The REAPER tests with --test-threads 1: 7 passed (the same 48 kHz correlations as round 3).

Main had not moved (base 1f4b37e). After the amend, the bundle was rebuilt from the clean tree, version dev-<sha> without -dirty.

Round 5, 2026-12-02: the user's design change, relayed by the supervisor. OpenRB-338 Delay becomes a send effect, like ReBirth's own send bus.
- The delay.send parameter is removed entirely; the plugins had not shipped, so there was no compatibility to keep.
- The Delay outputs only the echoes, with no dry pass-through.
- The REAPER generator rebuilds ReBirth's one shared delay: one Delay on a bus, fed by a REAPER send from each device track.
- Criterion 3 is reworded to the new behavior (echoes only, no dry). The description's design text (the "Delay" item, the dry passing through) is the original design; this note and criterion 3 supersede it.

Plugin (src/fx.rs):
- The input is mixed to mono, (L + R) / 2, and goes into the send bus at the reference gain g = f32(T[127] * T[127] + 1e-6) (fx::send_gain, fx::SEND_GAIN = 1.000001, T[127] = 1.0, tables T_TOP). This is the gain the mixer update (0x10012CCD) gives the send of a channel at level 127 whose DELAY knob is at 127.
- The bus is ReBirth's, f32(mono * g + s), on the 1e-6 guard the delay block leaves in each sample (the denormal guard kept). l and r are cleared, and the engine delay (slot 14, 0x1000F940) adds the echoes, panned by the delay's pan, into silence.
- DELAY_PARAMS has 5 entries; the SEND controller (0x80) is gone.

Generator (tests/reaper/chain.rs):
- Track 0 is the instrument; tracks 1..4 are the device tracks (named by the device, no folders), each with its inserts, fader and pan, going to the master.
- Track 5 is "Delay": a bus with the Delay, going to the master. It has an AUXRECV <track> 0 <vol> per device track (mode 0, post-fader, after the pan), with vol = T[send] of the channel. Where the DELAY level changes, vol is 1 under an AUXVOLENV of square points at the mixer updates (fx_delay's 808).
- The fader carries T[level], as before.

REAPER fact, measured in 7.86 with a temporary probe on a DC 0.5 source track:
- A send's volume envelope (AUXVOLENV) holds linear amplitude and multiplies the send's volume: a send of 0.5 gives 0.25; 0.5 under an envelope point of 0.5 gives 0.125; 1 under 0.5 gives 0.25; 1 under 0.25 gives 0.125. This is the same rule as the track volume envelope.

Tests:
- tests/fx.rs: the_delay_returns_the_echoes_of_the_mono_mix. The reference engine delay is fed the send bus at SEND_GAIN (asserted equal to send_gain(tables) and to f32(T[127]^2 + 1e-6)) and adds into zeroed l and r; it equals the plugin sample for sample. An impulse gives no dry sample (below 1e-5, the guard) and its echo at 16537 frames, panned.
- another_rate_is_resampled_with_its_latency: the Delay off now returns silence (peak < 1e-4) instead of passing the input.
- tests/fx_param_ids.txt: the delay.send line is removed.
- reaper.rs the_chain_projects_are_made: 6 tracks, 1 Delay, the four sends on the bus.

REAPER comparison (--test-threads 1, 2026-12-02), per bar peak / RMS:
- fx_delay: 0.00536 / 0.000388, 0.00576 / 0.000479, 0.00508 / 0.000435, 0.00587 / 0.000512. With the four Delays it was 0.0054 / 0.0004, 0.0058 / 0.0005, 0.0051 / 0.0004, 0.0059 / 0.0005: it holds, slightly lower in every bar.
- fx_inserts and fx_master_comp are unchanged (0.2536 / 0.0061 worst; 0.0484 / 0.0017).
- The rate test: the Delay in REAPER equals in-process bit for bit at 44.1 and 48 kHz. Its change from the dry signal is 1.61 (echoes only), and the 48 kHz loudness correlation is 1.0000.
- What remains in fx_delay is the panned-channel feed ((L + R) / 2 of the panned signal) and the 16-block update phase; I did not split it between them.

Docs:
- docs/plugin.md 14.1: the parameter table without delay.send; "The Delay is a send effect" with the reference gain and its addresses.
- 14.2: step 3 is one Delay on a send bus; the generator text covers the sends and AUXVOLENV, and the AUXVOLENV measurement is added to the REAPER facts.
- 14.3: the new fx_delay numbers and the old ones.
- 14.4: "four delay lines" is dropped.
- docs/plugin_usage.md section 8: the Delay as a send effect, and chain step 4.

Round 5 checks: cargo test --workspace --no-fail-fast 1345 passed, 0 failed, 8 ignored; clippy, nightly fmt and the wasm32 check clean; the REAPER tests with --test-threads 1: 7 passed (the numbers above); pluginval on the clean bundle after the amend. Main had not moved (base 1f4b37e).

Review round 1 (2026-12-02, send back):
- Defect 1, the web build: the process-wide RasterCache (cached_raster, drawn_raster, keep_raster, raster with its keep argument, the clock, raster_cache_stats) and the cached upload in part_texture are now cfg(not(target_arch = "wasm32")). The web flush_slice calls raster_uncached, which is main's raster, so the page keeps no CPU copy and its first frame is main's. Checked with cargo clippy -p orb-web --target wasm32-unknown-unknown -D warnings, clean. scripts/wasm-check.sh renders the engine (orb-wasm-check), not orb-ui, so it does not cover this.
- Defect 2: tests/reaper.rs had a 102-column line in a format! literal; it is split with a backslash continuation. No other added Rust line in the diff against 1f4b37e is over 100 columns.
- flush_threads: a part whose full size came from the cache in the frame (no preview) is no longer rasterized again on the background thread. The background job now follows only a job that used a preview.
- The notes' home-folder paths are replaced with ~ and $TMPDIR placeholders.

Review round 1, the activation's cost: FxCore::new with its 9088-block settle (SETTLE), timed by a temporary test (best of 5, release, this Mac). PCF 3.5 ms at 44.1 kHz and 4.0 ms at 48 kHz; Distortion 0.6 / 1.0 ms; Delay 1.2 / 1.6 ms; Compressor 1.5 / 1.9 ms. All are well under 50 ms.

Review round 1 checks: cargo test --workspace --no-fail-fast 1345 passed, 0 failed, 8 ignored; clippy -D warnings, native and wasm32 (-p orb-web), clean; nightly fmt --check clean; pluginval passed; the REAPER tests with --test-threads 1: 7 passed. The bundle is rebuilt from the clean tree after the amend.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Outcome:
- Four VST3 effect plugins in OpenRB-338.vst3 (OpenRB-338 PCF, Distortion, Delay, Compressor), running orb-engine's own effect objects.
- The Delay is a send effect (the user's decision of 2026-12-02): echoes only, its input at the send gain of a channel whose DELAY knob is at full (f32(T[127]^2 + 1e-6)); the REAPER projects rebuild ReBirth's one delay on a bus with a post-fader send per device track.
- Resizable editors with the effect's panel section, Help > About, and on the Compressor Options > Stereo Link (task-356, decided 2026-12-02).
- Three test songs, a REAPER project generator (tools/reaper_chain.py), and opt-in REAPER tests: the rebuilt chain, and the effects at 44.1 and 48 kHz.
- Criterion 10 passed: the user's listening check of 728412e, "still sound right", 2026-12-02, relayed by the supervisor. The user also confirmed the PCF fix (the PCF had not advanced its steps at 48 kHz).

Branch worktree-agent-aab0048e490061cab: one commit on main, amended after each round of 2026-12-02 (the notes have the rounds).

Class ids:
- PCF 238D10FE-0A19-4FC5-9BDE-6FECB058E8A4
- Distortion B74DC5A5-C4F0-4F26-8EC1-1FDB752D3AD6
- Delay B5B482F7-A4B1-4F4E-9561-79A3C095B9BB
- Compressor 5FE1B047-8B78-4226-9551-C07EC4712353

Parameters (19; the list is tests/fx_param_ids.txt):
- pcf.on, frequency, resonance, amount, wave (0..54), decay, lowpass
- dist.on, amount, shape
- delay.on, steps (1..32), sixteenths, feedback, pan
- comp.on, ratio, threshold, link (default off)
The instrument's class id, parameter ids and state are unchanged.

Fixed from the user's checks:
- At host rates other than 44.1 kHz the PCF's clock ran at 44100/rate of the host's (8.1% slow at 48 kHz), because FxCore::host_frame read the converters FxCore::process had taken out. Confirmed fixed by the user.
- Resizing redrew slowly and half painted: the effect editors re-rasterized every part at each step and flushed a frame late. They now share the instrument's resize mechanism (orb_ui::app::ResizeTrack) and flush at the frame's end. PCF resize frames: median 27.5 ms -> 0.03 ms.
- Cropped when small in REAPER: the minimum, 480x280, was larger than REAPER's FX area, and REAPER crops a larger view. The effects' minimum is now 120x120 and the section scales into any size (checked by eye in a scratch REAPER at 140x140 to 700x800). The instrument has the same crop below 536x485: task-357 (Decide).
- After a resize the panel showed blurred previews for about a second (the user's check of 8d509e2, a recording of REAPER's FX window): the settling took the first-open preview path (more than 8 parts missing at once). Now the old images stay, drawn scaled, until the exact size, rasterized on a background thread, replaces them; this is shared by the instrument and the effects. Test: a_host_resize_never_draws_coarser_after_it_stops.
- Process-wide cache of the rasterized part images (CPU, keyed by image and pixel size, only the sizes drawn, shared by the instrument and the effects): a reopen paints fully in its first frame in 1.3 to 2.7 ms (before: 2 frames, 62 to 636 ms). The instrument's look is unchanged (byte-identical screenshots).

Numbers:
- Each effect on a mono input equals the instrument's insert sample for sample.
- The linked Compressor equals the engine's process_stereo (the master compressor) sample for sample.
- Each effect at 48 kHz is independent of the call size (1, 333, 512, 4096 frames) and follows 44.1 kHz (50 ms loudness correlation above 0.95; the PCF was at 0.26 before the fix).
- REAPER at 44.1 and 48 kHz equals the in-process process side bit for bit.
- REAPER chain against orb render --idle-blocks 256, worst bar per song (peak / RMS):
  - fx_inserts 0.2536 / 0.0061
  - fx_delay 0.0059 / 0.0005 (one Delay on a send bus; with a Delay per device, the same)
  - fx_master_comp 0.0484 / 0.0017
- Threshold per bar: RMS 0.01, peak 0.3.
- Editor sizes in points: default PCF 480x387, Distortion 480x280, Delay 480x333, Compressor 480x333; minimum 120x120 for all four.
- Frame and open times before and after: docs/plugin.md 14.1 and the notes.

Tests:
- cargo test --workspace --no-fail-fast: 1345 passed, 0 failed (8 ignored). corpus_golden is included; the engine is unchanged.
- cargo clippy --all-targets -D warnings, cargo +nightly fmt --all --check and cargo check -p orb-ui --lib --target wasm32-unknown-unknown: clean.
- The REAPER tests (7 passed) and pluginval (passed) on the bundle of the committed code: see the last note.

Projects and install:
- tools/reaper_chain.py tests/songs/fx_chain/songs/*.rbs writes target/reaper_chain/NAME.RPP (--stems adds the device stems).
- Install: cargo xtask bundle orb-plugin --release, then copy target/bundled/OpenRB-338.vst3 into ~/Library/Audio/Plug-Ins/VST3.

Open: task-357 (Decide: the instrument editor's minimum size in hosts that crop it).
<!-- SECTION:FINAL_SUMMARY:END -->
