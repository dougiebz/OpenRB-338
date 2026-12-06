---
id: TASK-375
title: 'Plugin: the MIDI LED lights for the original''s 300 ms'
status: Done
assignee:
  - '@agent-chore'
created_date: '2026-12-04T11:24:00Z'
updated_date: '2026-12-04T13:31:00Z'
labels:
  - ui
  - player
milestone: m-7
dependencies:
  - TASK-373
references:
  - docs/midi.md
  - docs/plugin.md
  - crates/orb-ui/src/embed.rs
priority: low
type: enhancement
ordinal: 338700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-373 read the original's MIDI LED in the disassembly (docs/midi.md section 6.1): Rebirth.exe lights it green for 300 ms after any message of the input port (sub_4091FE: now > last && now < last + 300 ms of timeGetTime; the stamp sub_4091E5 in the input callback sub_408FD4; the frame set by the transport poll sub_42A058 at 0x42A6AE). The standalone app follows it (orb_player::midi_in::LED_TIME). The plugin's editor lights its MIDI LED for 0.1 s (crates/orb-ui/src/embed.rs MIDI_FLASH, docs/plugin.md section 10, set by task-201 before the original was read). The plugin was outside task-373's area, so it was left as it is.

Change: MIDI_FLASH to the original's 300 ms (orb_player::midi_in::LED_TIME), docs/plugin.md updated, crates/orb-plugin/tests/editor.rs's LED test adjusted.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The plugin's MIDI LED stays lit 300 ms after the snapshot's midi_in count changes, as the standalone's
- [x] #2 docs/plugin.md says 300 ms and points to docs/midi.md section 6.1
- [x] #3 cargo test -p orb-plugin passes
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. crates/orb-ui/src/embed.rs: MIDI_FLASH = orb_player::midi_in::LED_TIME in seconds (orb-player's midi_in is not cfg-gated in lib.rs, and orb-ui depends on it on every target, so the plugin build reaches it); the doc comment points to docs/midi.md 6.1. If the const is not accepted, fall back to 0.3 with a comment.
2. docs/plugin.md section 10 (the LEDs bullet, line ~1490): 0.1 s becomes 300 ms and points to docs/midi.md section 6.1.
3. crates/orb-plugin/tests/editor.rs the_leds_follow_the_snapshot_flags: the harness advances 16 ms per frame; assert lit after 18 frames (288 ms), dark after 19 (304 ms).
4. Run cargo test -p orb-plugin -p orb-ui, cargo clippy --all-targets -- -D warnings, cargo +nightly fmt --all --check. One commit (player,ui or ui), task Done with check-ac and final summary.
Not touched: docs/midi.md 6.2 says the plugin keeps its 100 ms (line 519-520); it is outside the listed files, so it is reported to the supervisor as a stale sentence.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-abe9378de40fe248f (based on local main a6d7629, reset per the supervisor).

Changed: crates/orb-ui/src/embed.rs MIDI_FLASH = orb_player::midi_in::LED_TIME.as_secs_f64() (it compiled as a const; orb-player's midi_in is not cfg-gated in orb-player's lib.rs and orb-ui depends on orb-player on every target). docs/plugin.md section 10 says 300 ms and points to docs/midi.md 6.1. crates/orb-plugin/tests/editor.rs the_leds_follow_the_snapshot_flags: lit after 18 frames (288 ms), dark after 19 (304 ms); the harness advances 0.016 s per frame.
Runs: cargo +nightly fmt --all --check exit 0; cargo test -p orb-plugin --test editor the_leds: ok, editor binary 43 passed; cargo test -p orb-plugin -p orb-ui: every test binary ok, 28 result lines, 0 failed; cargo clippy --all-targets -- -D warnings exit 0. Added lines are at most 100 columns.
Not changed, for the supervisor: docs/midi.md section 6.2 (line ~519-520) still says the plugin's MIDI LED stays at 100 ms (task-375 proposes the original's 300 ms there). It is outside this task's files, so it is left for the supervisor to decide.

Review round (coordinator, 2026-12-04): docs/midi.md section 6.1's LED sentence (around lines 519-520) said the plugin's LED stays at 100 ms; now it says the plugin's MIDI LED lights for 300 ms like the standalone's, with no proposal. Only that sentence changed. cargo +nightly fmt --all --check exit 0.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
task-375: the plugin's MIDI LED lights for 300 ms, the original's time (docs/midi.md 6.1), from orb_player::midi_in::LED_TIME (branch worktree-agent-abe9378de40fe248f, one commit on local main a6d7629).
- crates/orb-ui/src/embed.rs: MIDI_FLASH is LED_TIME in seconds (was 0.1).
- docs/plugin.md section 10: 300 ms, pointing to docs/midi.md 6.1.
- docs/midi.md section 6.2 (the MIDI LED sentence): the plugin's LED lights for 300 ms too; it no longer says 100 ms.
- crates/orb-plugin/tests/editor.rs: the LED test asserts lit at 288 ms and dark at 304 ms.
Tests: the editor test the_leds passes; cargo test -p orb-plugin -p orb-ui all ok (0 failed); clippy -D warnings exit 0 (before the docs-only amend); nightly fmt --check exit 0.
<!-- SECTION:FINAL_SUMMARY:END -->
