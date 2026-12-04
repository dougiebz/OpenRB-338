---
id: TASK-364
title: >-
  Plugin: Output Routing Delay boxes send a separated channel's echoes to its
  own output
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-03T07:49:00Z'
updated_date: '2026-12-03T09:04:00Z'
labels:
  - player
  - ui
  - docs
milestone: m-7
dependencies: []
references:
  - crates/orb-plugin/src/routing.rs
  - crates/orb-ui/src/routing_window.rs
  - docs/plugin.md
priority: medium
type: feature
ordinal: 331700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why (the user, 2026-12-03): with a device out of Mix-L/R (Options > Output Routing, docs/plugin.md 13.1), its delay echoes stay in Mix-L/R, as ReBirth's ReWire did ([C], docs/rewire.md sections 4 and 6: the send at 0x1001364A runs for a routed channel, and the delay return at 0x10013844 goes to the master buses only). In a DAW the device is then split across two tracks: muting or processing its track leaves its echoes in the Mix. A Reddit commenter asked for per-machine outputs with the delay kept (their other ReBirth plugin calls it "Effects per Instrument").

What (the user's design, 2026-12-03):
- The Output Routing window gets a "Delay" checkbox under each of the four devices in the "To Mix-L/R" column (303-1, 303-2, 808, 909), shifted right as a sub-item of its device.
  - Tooltip, for example: "Unchecked: this channel's delay echoes go to its own output instead of Mix-L/R."
  - Adjust the window's explanatory text ("Each box is one of the plugin's outputs." and the rest) to describe the Delay boxes.
- Checked (the default): the channel's echoes go to Mix-L/R. With the device unchecked this is today's behavior, unchanged.
- Unchecked: the channel's echoes go to the device's own output (aux bus 1..4) instead of Mix-L/R. Mix-L/R then has nothing of that channel.
- The coupling:
  - checking a device checks its Delay;
  - unchecking a Delay unchecks its device;
  - unchecking a device leaves its Delay as it was;
  - checking a Delay while its device is unchecked is allowed.

  So a checked device always has a checked Delay; the reachable states are (on, on), (off, on) and (off, off).
- The engine: a channel whose echoes leave the Mix needs its own delay line, fed only by its send, returning into its own output.
  - The delay is linear, so the echoes summed over all outputs equal the single delay's, up to f32 rounding of the separate lines.
  - With every Delay checked the output must stay bit-identical to now: the corpus, export_equal, tests/outputs.rs and the routing tests are unchanged.
  - With a Delay unchecked, the Mix keeps the shared delay for the other channels.
  - The separate line uses the same delay settings, pan and feedback as the shared one, and the echo is panned as ReBirth pans the delay return.
- The preview (task-358) ignores Output Routing: all to the Mix, aux outputs silent. It ignores the Delay boxes too.
- The state: new keys default to checked, so released states and projects load and sound as before (the plugin-state rule).
- The drum outputs ("To 808"/"To 909") are unchanged: they carry raw voices, and the delay is per channel.
- Docs: docs/plugin.md 13.1 and docs/plugin_usage.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Output Routing shows a Delay checkbox under each device in To Mix-L/R, indented, with a tooltip, and the window's text describes it
- [x] #2 Checking a device checks its Delay, unchecking a Delay unchecks its device; the states are kept in the plugin state with checked as the default, and released states load unchanged
- [x] #3 With a device and its Delay unchecked, its echoes are on its own output and absent from Mix-L/R; the summed outputs match the shared delay within f32 rounding (test)
- [x] #4 With every Delay checked the output is bit-identical to before (corpus, export_equal, outputs and routing tests unchanged); the preview ignores the Delay boxes
- [x] #5 docs/plugin.md 13.1 and docs/plugin_usage.md describe it
- [x] #6 The user reviews the window and the routing in a DAW
- [x] #7 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Engine (orb-engine): OutputRouting gets delay_to_mix: [bool; 4] (bits 26..29 after the 26 tap bits; default all true). Taps grow by 8 echo blocks (TAP_ECHO = 26: echo L/R of channel c at TAP_ECHO + 2c, + 2c + 1; TAP_WIDTH 34); the aux bus count stays 26 (routing::AUX_OUTPUTS = TAP_ECHO).
2. Echo lines: ProcessState gets four per-channel delay lines (atomic cells as the shared line) behind a OnceLock, allocated only by ProcessState::enable_echo_lines (the player's enable_taps, on the main thread at the activation); engines without them (CLI, corpus, export, UI) ignore the Delay bits and allocate nothing.
3. Frame::block_taps: a channel whose Delay is unchecked adds send x bus into its own send block instead of the shared send bus (same expression, same order). After the shared delay (0x10013844), SendEffect::echoes runs the live lines with this block's values of the shared delay (the smoothed pan gains gl/gr unrounded, the feedback, the read and write positions): out L = f32(x*gl), R = f32(x*gr), line[w] = f32(x*fb + s), the send refilled with 1e-6. A line becomes live (refilled with 1e-6) when its Delay is unchecked; it stays live (the tail rings out on the device output, its send then 1e-6) until the delay is disabled or slot 6 refills the shared line (song switch, msg 33). Default routing: nothing changes, the echo taps are 0.
4. Plugin: device bus c's L/R = the dry tap plus echo L/R (routing::device_side: the dry tap unchanged when the echo is exactly 0, so every Delay checked is bit-identical), at 44.1 kHz and through the resampler. Preview: OutputRouting::default() and zero taps, so it ignores the Delay boxes.
5. State: keys "delay.303-1" .. "delay.909" appended to ROUTING_IDS; absent = checked; a checked device forces its Delay checked on load.
6. UI: a "Delay" box under each device in To Mix-L/R, indented, tooltip; coupling (check device -> check Delay; uncheck Delay -> uncheck device); window text adjusted.
7. Tests: engine (default bit-identical with lines enabled; echoes absent from the Mix bit-exactly vs send 0; echo taps + master equal the shared delay's within f32 rounding; tail rings out after re-check; disable/slot 6 kill lines), plugin outputs.rs (Mix and device bus with the Delay off, the summed check, preview), routing/state round trip, window coupling, no_alloc.
8. Docs plugin.md 13.1, plugin_usage.md; Decide task for the in-flight echo question (recommendation implemented).
9. fmt, clippy, cargo test --workspace, corpus; bundle; editor_preview screenshot.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a01dffd026d458596 (from main 3692f43).

Research: the send (0x10013650, Frame::block_taps) and the shared delay (slot 14 0x1000F940, loop 0x1000FA34, Delay::process) are already modelled from the disassembly; the echo lines reuse the loop's exact expressions (x = line[rd]; f32(x*gl), f32(x*gr) with gl/gr the smoothed gains unrounded as 0x1000F9BB uses them; line[w] = f32(x*fb + s)) with the same block values, so no new IDA work was needed and no new fact about the original was found. IDA not opened.

Engine (orb-engine):
- frame: OutputRouting.delay_to_mix [bool;4] (bits 26..29; ROUTING_BITS 30); TAP_ECHO 26, TAP_WIDTH 34 (8 echo taps, L/R per channel). block_taps: a channel with its Delay box off adds send*bus into Frame::echo_send[c] (same expression and order) instead of the shared bus; after the shared delay, SendEffect::echoes runs the live lines into the echo taps (or the scratch without taps). With every box on nothing new runs and the echo taps are 0.
- delay.rs: Delay keeps the enabled block's (gl, gr, fb, read, write) and runs each live line with them. A disabled delay stops every line (as it refills the shared one, 0x1000FAD1).
- process.rs: EchoLines (4 x 131072 atomic cells, 2 MiB, a live flag each) only in a handle made by ProcessState::with_echo_lines; refill_delay_line (slot 6: song switch, msg 33) stops them.
- Failed first design: a OnceLock in ProcessState, allocated lazily by Audio::enable_taps. orb-player's tests/no_alloc.rs the_callback_crates_hold_no_lock bans the text "Once" in the engine; replaced by the construction-time handle (Player::with_process, used by the plugin's activation on the main thread).
- Failed first numerics: the lines refilled with and their sends emptied to the 1e-6 guard as the shared line. The sum check was then off by 2.7e-6 (the extra guards, 1e-6/(1-fb) per line); lines and sends now start at 0 and are emptied to 0, and the sum is within 6.2e-8 (one f32 ulp of the master).

Plugin: routing::device_side(dry, echo) = dry when echo == 0.0, else f32(dry + echo) (keeps -0.0, so all-checked is bit-identical); core::side() for both the 44.1 kHz path and the resampler (each side resampled). AUX_OUTPUTS = TAP_ECHO (26, unchanged). State keys delay.303-1 .. delay.909 appended to ROUTING_IDS; absent = checked; from_saved forces a device in the Mix to its Delay checked. The REAPER fixtures (tests/reaper/*.RPP) regenerated with `cargo run -p orb-plugin --example reaper_fixtures`: their embedded state now has the four new keys.

UI: routing_window: a "Delay" box under each device, indented 18 pt, tooltip "Unchecked: this channel's delay echoes go to its own output instead of Mix-L/R."; toggle() holds the coupling; two more text lines. Screenshots: scratchpad wa01/shots/routing_default.png and routing_delay_off.png (editor_preview --ppp 1 --click 140,6 --click 175,94 [--click 535,505 --click 512,574] --screenshot OUT.png; clicks in the screenshot's pixels).

Design choices (not settled by the task):
- In-flight echoes when a box changes: they ring out where they were sent (the line runs on after re-checking until the delay is disabled or slot 6). Decide: task-365 (recommendation: keep this).
- The echo on the device output is not scaled by the master gain or the master compressor (they act on the master buses only, and the dry tap has neither either).
- Lines carry no 1e-6 guard (see above).

Numbers:
- engine an_unchecked_delay_box_moves_the_echoes_to_the_channels_output: master with the box off == master with the channel's send at 0, bit for bit (15 blocks); master + m*echo vs the shared-delay master: worst 6.24e-8 over 48 blocks, all 4 channels (bound 4 f32 eps = 4.8e-7).
- plugin a_device_with_its_delay_unchecked_has_its_echoes_on_its_own_output: delay_303 (303-1) at 44.1 and 48 kHz and delay_pan0 (808, pan hard left) at 44.1 kHz: Mix peak < 1e-3, echo peak > 0.01 on the device bus, shared Mix - (own Mix + m*echo) within 2.5 LSB (truncation of both int16 renders), other 25 buses bit-identical.
- Corpus: orb compare --manifest tests/refs/manifest.json --set diag,app,shipped: 176 of 176 EQUAL; corpus_golden and export_equal pass.
- cargo test --workspace (no ORB_* set): 1377 passed, 0 failed, 8 ignored. clippy --all-targets -D warnings clean, cargo +nightly fmt --all --check clean.

Review round 1 (the user's review of the build, 2026-12-03, through the coordinator):
1. task-365 decided: option A, as implemented. task-365 set Done with that final summary; task-364's dependency on it removed.
2. The window's header is the user's wording, three lines (routing_window::HEADER): "Each checkbox is one of the plugin's outputs." / "Unchecked, an output leaves the Mix or the instrument's channel." / "Delay checkbox changes where delay's echoes are routed: the Mix or the instrument's channel."; each a wrapping label inside a scope of the three columns' width (3 x 110 pt + spacing), so the long line wraps instead of widening the window.
3. The Delay tooltip follows the box's state (routing_window::delay_tooltip): checked "Echoes routed to Mix-L/R", unchecked "Echoes routed to 303-1" (303-2, 808, 909).
4. docs/plugin.md 13.1, plugin_usage.md, ui_spec.md updated; tests: routing_window::tests::the_delay_tooltip_says_where_the_echoes_go, tests/editor.rs (the header in the window, the checked tooltip on the 808's Delay, the unchecked tooltip on the 303-2's Delay, the window still inside the smallest plugin window). Screenshots regenerated (wa01/shots/routing_default.png, routing_delay_off.png).

AC 6: the user checked the dev-a3e6f68 build on 2026-12-03 (installed in ~/Library/Audio/Plug-Ins/VST3; the window and the DAW steps) and said "good" (relayed by the supervisor).

Review round 2 (the reviewer's send back, 2026-12-03):
1. The commit subject names engine first ("engine,player,ui: ..."); the body is wrapped at 72 columns.
2. The send address, checked in the disassembly (idalib, a read-only copy of ReBirth.dll.i64, closed with save=false): sub_10013444 loads the send gain at 0x10013634 (fld [edi+esi*4+0B4h]) and the send bus pointer at 0x1001362D (+0xBC), then jmp 0x10013648 enters the loop at 0x10013650 (fld [edx]; fmul st, st(1); fadd [eax], four samples a pass, ecx = 15 down); 0x1001364A (loc_1001364A) is the back edge's target (jnz 0x10013698) and stores the previous pass's last two sums; 0x1001369A/0x1001369D store the last pass's. So 0x1001364A..0x1001369D is the loop and 0x10013650 its entry, both right. docs/rewire.md section 4 (the range was given as ..0x1001369A) now says this; docs/plugin.md 13.1 and the comment in frame/mod.rs name the range and the entry.
3. docs/plugin.md 13.1: the feedback is f32(fb * (1/127)) (delay.rs FB_SCALE, the update's fild/fmul at 0x1000F8D7), not fb/127.
cargo +nightly fmt --all --check clean; cargo test -p orb-engine 301 passed, 0 failed, 2 ignored (docs and a comment only).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Options > Output Routing has a "Delay" box under each device of To Mix-L/R (303-1, 303-2, 808, 909), indented, with the tooltip "Unchecked: this channel's delay echoes go to its own output instead of Mix-L/R." and two more lines of window text. Checking a device checks its Delay, unchecking a Delay unchecks its device (routing_window::toggle); the states (on, on), (off, on), (off, off) are kept in the plugin state as delay.303-1 .. delay.909, absent = checked, so released and task-300 states load unchanged.

Unchecked, the channel's delay send goes to an echo line of its own (4 lines, 2 MiB, made with the plugin's player at the activation, ProcessState::with_echo_lines), run with the shared delay's block values (length, feedback, smoothed pan gains, positions; the loop of 0x1000FA34), whose left and right echoes are added to the device's bus sides (f32(tap + echo)); the Mix has nothing of the channel. The echo has no master gain or master compressor, as the dry tap. With every Delay checked the output is bit-identical (no line runs, echo taps 0, device_side returns the tap). The preview ignores the boxes. Echoes in flight ring out where they were sent (the user decided option A on 2026-12-03, task-365). Review round 1: the user's header text and a state-dependent Delay tooltip ("Echoes routed to Mix-L/R" or "to 303-1").

Numbers: the master with the box off equals the channel not sending bit for bit; master + m*echo vs the shared delay's master: worst 6.2e-8 (engine, all 4 channels); in the plugin within 2.5 LSB at 44.1 and 48 kHz (delay_303, delay_pan0). Corpus 176 of 176 EQUAL; corpus_golden and export_equal pass. cargo test --workspace 1378 passed, 0 failed, 8 ignored; clippy and nightly fmt clean. REAPER fixtures regenerated (their state has the four new keys).

Branch worktree-agent-a01dffd026d458596, one commit on main 3692f43. AC 6: the user checked the dev-a3e6f68 build (the window and the DAW steps) on 2026-12-03 and said "good" (relayed by the supervisor).
<!-- SECTION:FINAL_SUMMARY:END -->
