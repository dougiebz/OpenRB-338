---
id: TASK-347
title: 'Radio mode: stop at the loop end and prefetch the next song'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-11-30T19:22:00Z'
updated_date: '2026-11-30T21:20:00Z'
labels:
  - ui
  - player
milestone: m-6
dependencies: []
references:
  - crates/orb-ui/src/web.rs
  - crates/orb-player/src/lib.rs
  - docs/web.md
priority: high
type: bug
ordinal: 316700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user's report (2026-11-30, iPhone, web app): in radio mode, at the loop end the song wraps and plays its loop start again for a while before the next song begins.

Cause: App::web_radio_frame (crates/orb-ui/src/web.rs) checks the transport once per drawn frame. It sees the loop end only after the position has jumped back to the loop start (collection::loop_wrapped). Only then does it pick the next song and start the download of the song and, if not cached, its mod. Nothing stops the player meanwhile, so the old song plays from its loop start until the new song is downloaded, loaded and its player is ready. On a phone that is a second or more.

Full fix (decided by the user, 2026-11-30):
1. Stop at the loop end itself. Add a player command (orb-player Command, not a message of the original's; e.g. StopAtLoopEnd(bool) or an "end at loop end" flag), applied in the audio thread. While it is set, the song stops at the sample where it would wrap: no tick of the loop start is played. The page tells radio mode the song ended through the snapshot (e.g. a counter or flag), not through frame-sampled position. This also replaces loop_wrapped for radio, which closes task-345 items 1 (a manual locate back to the start counts as a wrap) and 2 (a frame gap longer than a bar misses the wrap).
   - Only radio mode sets it. Off when radio mode is off, so normal looping and the desktop app and plugin are unchanged.
   - A stop by the user still stops, and Play after the auto stop plays the same song (radio waits for the next end).
2. Prefetch the next song. Once a song plays in radio mode, pick the next random song and download it and its mod into the page's cache (the same fetch path and cache as an open; respect the cache LRU). At the end, open the prefetched pick, so the gap is the load only. If the prefetch failed or is not done, fall back to picking and fetching then (as now), with the song stopped.
3. The skip button and the turn-on keep working; the skip may use the prefetched pick.
4. docs/web.md 9.5 describes the stop at the loop end and the prefetch.

Where: crates/orb-player (the command, the engine or player stop at the loop end, snapshot), crates/orb-ui/src/web.rs (web_radio_frame, Radio), crates/orb-ui/src/collection.rs (loop_wrapped if no longer used by radio), docs/web.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In radio mode the song stops at the exact sample of its loop end: a test renders the player with the command set and shows no sample of the loop start after the loop end (silence or the tail of releases only), and normal looping is unchanged with the command off
- [x] #2 The page learns the end from the player snapshot, not from a frame-sampled position: a manual locate to the loop start does not switch songs, and a frame gap longer than a bar does not miss the end (tests)
- [x] #3 The next random song and its mod are fetched into the page cache while the current song plays, and the end opens that pick; a failed or unfinished prefetch falls back to picking at the end
- [x] #4 The skip button, the turn-on and the radio=true link still work
- [x] #5 docs/web.md 9.5 describes the stop at the loop end and the prefetch
- [x] #6 The user checks it on the phone (Brave via the extension may do the first check)
- [x] #7 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. orb-engine: Sequencer.stop_at_loop_end and loop_ends; at the original's wrap test in tick(), when set: apply events up to loop_end-1, count, halt, locate to the loop start, no wrap. Off by default, so every render is unchanged.
2. orb-player: Command::StopAtLoopEnd(bool) (a player-level flag set on the current engine each call, so it holds for every song), Snapshot.stop_at_loop_end and loop_ends, wire format (command 34, two snapshot fields).
3. orb-ui web.rs: radio sends the command when the snapshot disagrees with radio mode; the end is loop_ends rising within a player generation (loop_wrapped removed); prefetch the next pick (song and default mod) with fetch_file serial 0 (no dialog) into the cache and the memory file system; the end and the skip open the pick, a failed one is repicked.
4. Tests: an orb-player live test (bit-identical before the end, stopped at the loop start, quiet tail, looping unchanged with the command off), wire round trips, cargo test --workspace (corpus and golden).
5. docs/web.md 9.5. Build the page and serve it on the LAN for the user's phone check.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a712731021c4fcaee (rebased onto 0a7802f).

Implementation (before the user's phone check):
- orb-engine: Sequencer.stop_at_loop_end / loop_ends (seq.rs, tick(): at the original's wrap test 0x1001EFD6/0x1001EFF3, events applied to loop_end-1, then halt + locate(loop_start) instead of the wrap). The clock runs once per block, so "the exact sample" is the block (BLOCK frames) that would have wrapped, as in the original; the block renders with the devices stopped (only release tails).
- orb-player: Command::StopAtLoopEnd(bool) is a player-level flag (set on the current engine every call, so it holds for pending and new songs), Snapshot.stop_at_loop_end and loop_ends, wire command 34 and two snapshot fields (round-trip tests extended).
- orb-ui web.rs: the page sends the command when the snapshot's flag differs from radio mode (so a restarted audio player gets it back); the end is loop_ends rising within one player generation; collection::loop_wrapped and its test removed (closes task-345 items 1 and 2 for radio). Prefetch: web_radio_prefetch picks while a song plays (one try per document), downloads the song and its default mod with fetch_file(serial 0: no dialog) into the cache and the memory file system (so it also works with no Cache API, e.g. plain http); web_radio_pick opens it at the end or on skip; a Failed prefetch or a pick equal to the open song is repicked.
- Not decided/noted: a modified song now stops at its loop end (status line says Radio Mode keeps it; Play plays it again); an open that finds the prefetch still Running starts its own download of the same files (cache hit if the first finished).
Evidence:
- orb-player/tests/live.rs the_stop_at_the_loop_end_leaves_no_loop_start: 240 calls of diag 303_slide_accent over bars 0..2; with the command on, the calls before the end are bit-identical to the looping render, loop_ends==1, playing false, tick 0 (loop start), tail peak < 50 over the last 20 calls, the command off loops (peak > 1000, loop_ends 0).
- cargo test --workspace: 131 test binaries, 1287 passed, 0 failed (includes corpus_golden, the wire round trips). cargo clippy --all-targets -- -D warnings: clean. cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings: clean. cargo +nightly fmt --all --check: clean.
- Web page built with scripts/build-web.sh --index (index of 2026-11-30 from task-338); served over https (the dev cert, as task-329) on port 8347 for the phone check.

Criterion 6: the user checked it on the phone on 2026-11-30 and said good (also accepts that a modified song stops at its loop end). Criteria 1, 7: live test and cargo test/clippy/fmt above; 2: the end is Snapshot::loop_ends (design; no position sampling); 3, 4, 5: the page code, docs/web.md 9.5, and the phone check.

Review round 1 (send back), fixed in the amended commit:
1. Criterion 2 tests added in orb-player/tests/live.rs with the flag on: a_locate_to_the_loop_start_is_not_a_loop_end (a locate to the loop start while playing leaves loop_ends 0 and keeps playing; the loop end later ends it once) and a_stretch_longer_than_a_bar_across_the_loop_end_is_one_end (240 calls rendered with no snapshot read between: loop_ends == 1, stopped at the loop start, still 1 after 20 more calls).
2. The prefetch now takes the mod through App::resolve_mod_file (the song's INFO name from the index, so settings.preferred_mod and mods::find_preferring apply), not default_mod.
3. docs/web.md 9.5: the false "joined by the open's own" is replaced by what happens (the open starts its own download of the still-lazy files; the prefetch writes the same bytes; a failed or open-song pick is repicked); the "supervisor's default" sentence is replaced by: a modified song stops at its loop end and radio mode keeps it.
4. seq.rs: the stop branch now comes after the record merge (merge_all up to loop_end-1, as the wrap path does); the flag-off path is untouched.
5. web.rs: OUTPUT.with(|o| o.borrow()...) reverted to with_borrow (no reason for the change).
Re-run: fmt, clippy native and wasm32 orb-web clean; cargo test --workspace 131 binaries, 1289 passed, 0 failed.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Radio mode now stops at the loop end and prefetches the next song. Player: Command::StopAtLoopEnd(bool) (a player-level flag, only radio mode sets it); with it on, Sequencer::tick (orb-engine) halts and locates to the loop start at the block that would wrap, counting it in Snapshot::loop_ends; off, every render is unchanged. Page (orb-ui web.rs): the end is loop_ends rising within a player generation (loop_wrapped removed, closing task-345 items 1 and 2 for radio); the next random song and its default mod are fetched ahead through fetch_file (cache, LRU, no dialog) into the cache and the memory file system; the end and the skip open the pick, a failed or equal pick is repicked. docs/web.md 9.5 updated. Tests: orb-player live test the_stop_at_the_loop_end_leaves_no_loop_start (bit-identical before the end, stopped at the loop start, tail peak < 50, looping unchanged with the command off), wire round trips; cargo test --workspace 1287 passed 0 failed (corpus and golden included), clippy native and wasm32 orb-web clean, nightly fmt clean. The user checked it on the phone on 2026-11-30 ("good"), which also accepts that a modified song stops at its loop end. Branch worktree-agent-a712731021c4fcaee, one commit on 0a7802f.
<!-- SECTION:FINAL_SUMMARY:END -->
