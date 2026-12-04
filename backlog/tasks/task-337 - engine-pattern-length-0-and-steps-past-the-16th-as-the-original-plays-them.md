---
id: TASK-337
title: 'engine: pattern length 0 and steps past the 16th as the original plays them'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-11-30T11:59:00Z'
updated_date: '2026-12-01T14:49:00Z'
labels:
  - engine
  - re
milestone: m-5
dependencies:
  - TASK-339
references:
  - docs/song_load.md
  - docs/original_bugs.md
priority: low
type: bug
ordinal: 307700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the original's 303, 808 and 909 step functions do not bound the pattern length or the step (docs/song_load.md 4.6 "The pattern length", docs/original_bugs.md OB-27, found in task-319). A file can hold a length of 0..255 (the exe copies the header unchanged: sub_434202, sub_432E6E, sub_43363E).

- Length 0: the step position is (t - base) mod (48*len) by an unsigned div (303 0x10025423 in sub_100253A0, 808 0x10027713 in sub_10027690, 909 0x1002AB49 in sub_1002AAC0), so the original raises a divide error on every call of the step function, before the bar-line latch, so the device never leaves the pattern; the render call faults as the PCF's does (OB-6, SafeSoundCallback 0x1001AE40) and the export repeats a stale buffer (OB-8) [G: the effect, by analogy with OB-6]. orb instead returns from the step (tb303.rs, tr808.rs, tr909.rs: `if period == 0 { return; }`): that device is silent and the rest of the song plays.
- Length 17..255: the original reads step s at pattern + 2 + 6s (303) or + 12s (drums), i.e. the following pattern's header and steps shifted by two bytes, and past pattern 31 the device's live parameter block (303 +0xC7C, 808 +0x1890, 909 +0x1891) and beyond. orb reads zeros there (`p.get(at + i).copied().unwrap_or(0)` on a slice of one pattern): on a drum no hit, but on the 303 a zero step has rest = 0, so orb plays note 0 (a C) with the gate open, no accent and no slide (`note_on_semis`, tb303.rs). orb's 303 must change to match the original too, not only the drums.

What to do: model both as the original does. For length 0, a fault like frame::Fault::PcfZeroLength (the render call ends; Engine::fault records it; the CLI warns). For steps past 16, read the bytes after the pattern from the device's pattern array and live block laid out as the DLL's object (what to read past the live block, where the object's content is not known, is task-339, a Decide task this one depends on). Confirm on the test machine with rbhost: diag songs with a 303, an 808 and a 909 pattern of length 0 and of length 20 and 255 (the next pattern holding known steps), then add them to the corpus. Update docs/song_load.md 4.6, OB-27 and docs/song_json.md section 3 ("A pattern", the length text) to the new behavior.

No corpus song and no song of the user's third-party collection plays such a pattern (love_sees_no_colour.rbs holds 909 D2/D3 of length 32 but never selects them), so nothing changes for the existing renders.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A pattern of length 0 on the 303, 808 or 909 faults like the original (the render call ends, recorded as a fault), checked against rbhost renders of new diag songs
- [x] #2 A step past the 16th reads the bytes after its pattern as the DLL does, checked against rbhost renders of diag songs with lengths 20 and 255
- [x] #3 The new diag songs are in the corpus and the corpus is equal
- [x] #4 docs/song_load.md 4.6, docs/original_bugs.md OB-27 and docs/song_json.md describe the new behavior
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. IDA (read-only copy of ReBirth.dll.i64): confirm that the three step functions write nothing before their div, the order of the LAST_STEP store against the step read, the object layout after the patterns (live block, then the panel's changed flags), and where the clock stores the last tick relative to the step loop.
2. Engine: SongDevice::step returns Result<(), ZeroLength>; Devices::step_all calls the devices in the song's order and maps a zero length to frame::Fault::PatternZeroLength { device, pattern }; Sequencer::tick returns Result<bool, Fault> and returns before the last tick is stored (0x1001F479), so every later block faults again; Frame::block ends the block there (the existing fault path: the render call ends, Engine::fault records it, the export repeats its buffer).
3. Engine: the 303, 808 and 909 read the pattern header and the step bytes from one virtual object: the 32 patterns, then the live block (orb's live array, laid out as the DLL's), then zeros (task-339 option A). The gate path (not in the original) ignores the zero length as before.
4. CLI: drums_playing counts a played drum pattern of length above 16 as playing, since its steps read other bytes; the warning names the new fault.
5. Diag songs (gen_specs.py): 303, 808 and 909 with a pattern of length 0; of length 20 and 255 with the next patterns holding known steps; one each reading into the live block (pattern 31, steps 16 and 17 only). Render with rbhost under all permits of redc-win-run, compare with orb, add them to the corpus (tools/rbcorpus.py capture diag NAMES).
6. Tests: unit tests of the reads and of the fault; export_equal and the CLI fault test accept the new faulting songs; corpus equal.
7. Docs: song_load.md 4.6, original_bugs.md OB-27, song_json.md section 3, the diag README; the [G] of the length-0 effect confirmed or refuted by rbhost.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a0b7b8416f72b59f7

IDA (copy of ReBirth.dll.i64, read-only, closed save=false, deleted):
- 303 step sub_100253A0: before the div at 0x10025423 it only reads (cur pattern +0xC94, the header at +0x3C + 98p, sub_1001FCB0 song mode, pat_start +4). No store before the div. The step bytes: pointer var_1C = +0x3C + 98*cur (0x100253CC, re-taken at the bar line 0x1002554C), step pointer var_1C + 2 + 6*step (0x1002557D..0x10025582) passed to the note-on loc_10023CD4; LAST_STEP +0xC85 stored after the note-on (0x10025592).
- 808 step sub_10027690: no store before the div at 0x10027713; LAST_STEP +0x18AD stored at 0x10027787, before the read; AC read at 0x1002780F, then bytes 1..11 one by one with the trigger sub_10027894 between them (0x1002784E..0x1002786B).
- 909 step sub_1002AAC0: no store before the div at 0x1002AB49.
- Clock sub_1001EF20: pos stored at 0x1001EF69 before the step loop; the step loop 0x1001F433..0x1001F473 (vtable +4); the last tick [edi+8] stored at 0x1001F479 after the loop. So a faulting step leaves the last tick old: every later block reaches the step loop again and faults again (the position advances by one block per call).
- Mixer block sub_10013444: the counter and the mixer update (0x1001344D..0x10013461), then the clock (0x1001346A), then the meter index (0x10013476): orb's Frame::block_taps has the same order, so a fault in the clock ends the block before the meter index, as orb's existing fault path does.
- Object layout: 303 patterns +0x3C..+0xC7C, live +0xC7C..+0xC88 (12 bytes), then the changed flags +0xC88 + ctrl (not modelled); 808 patterns +0x50..+0x1890, live 32 bytes, flags +0x18B0; 909 patterns +0x51..+0x1891, live 33 bytes, flags +0x18B2. orb's live arrays hold the DLL's bytes in the DLL's order (909 20..22 permuted), so the reads past pattern 31 use them directly; past them orb reads zeros (task-339 A), where the original reads the panel's changed flags and the run-time state.

Implementation:
- frame/mod.rs: Fault::PatternZeroLength { device, pattern } (address() 0x10025423 / 0x10027713 / 0x1002AB49, Display names the pattern A1..D8); frame::ZeroLength; SongDevice::step returns Result<(), ZeroLength>; Devices::step_all steps in the song's device order and ends at the first zero length. seq.rs: Sequencer::tick returns Result<bool, Fault>, returning before last_tick = t (0x1001F479). Frame::block_taps propagates it with ? (the existing fault path ends the block and the render call; Engine::fault records it).
- tb303.rs, tr808.rs, tr909.rs: object_byte(off) reads the 32 patterns, then the live array, then 0 (task-339 A); step reads the current pattern's header and the step bytes through it; a zero length returns Err before any store; the gate path (task-218, not original) ignores the Err (no state changed).
- orb-cli render.rs: drums_playing counts a played drum pattern of length 0 (enabled or not: without it the CLI built placeholders and the off 808 in patlen0_808_off did not fault) and, when enabled, of length above 16; the fault warning now says the original's render calls fault and the export is silent or repeats earlier audio (a mid-loop fault repeats a chunk, not silence).
- Failed first try: patlen0_808_off rendered the 303 line with no warning, because the CLI gave no samples (808 off) and the placeholder 808 has no step; fixed in drums_playing as above.

Diag songs (tests/songs/diag/gen_specs.py, 12 new, 157 in all): patlen0_303, patlen0_808_off, patlen0_909, patlen20_303/808/909, patlen255_303 (2 bars), patlen255_808/909 (4 bars), patlen_live_303 (D8 len 17, envmod 0 so live step 16 plays), patlen_live_808/909 (D8 len 18: steps 16 and 17 read live bytes 0..23). Only reads within the patterns and the live block, so they test what orb models exactly.

rbhost: capture script holding all 6 permits of redc-win-run (5 under owner worktree-agent-a0b7b8416f72b59f7-hold, 1 by run.py under the branch name), released after (locky list: 6 available, no holders):
  tools/rbcorpus.py capture --work SCRATCH/rbhost diag patlen0_303 ... patlen_live_909
All 12 rbhost hashes equal orb's renders on the first run (sha256 prefixes): patlen0_303 c9f10e100bec5ffc, patlen0_808_off 0a90d04342bfc159 (= silence), patlen0_909 adcce1c189c56267, patlen20_303 83c1e618ae6c4eb2, patlen20_808 5d56fc7e05b0df72, patlen20_909 1eba84a7ac5344bd, patlen255_303 d0c7e8e5596ce099, patlen255_808 a36709ff47db9f22, patlen255_909 e4e19f4f2360ff2b, patlen_live_303 28e01a43eb274657, patlen_live_808 7629771fc9da6c99, patlen_live_909 297d732b1ab046ec.
This confirms the [G] of OB-27's length-0 effect (the render call faults as OB-6, every later call too; a mid-loop fault repeats the last written chunk, OB-8) and the reads past the 16th into the next patterns and the live block.

Before (main's orb binary, built 2026-11-21, the old skip and zeros), orb compare against the new references: all 12 DIFFERENT, e.g. patlen0_808_off first difference at frame 66 (orb -53, ref 0), patlen0_303 at frame 88064 (orb 0, ref 1), patlen20_808 at frame 88192 (orb -38, ref 101), patlen_live_909 at frame 89536 (orb 0, ref -1370).
After: orb compare --manifest tests/refs/manifest.json --set diag: 157 of 157 equal (5 warn of a fault: patlen0_303 44 calls from block 10467, patlen0_808_off 87 calls from block 9089, patlen0_909 44 calls from block 10467, the two pcf wave127 songs).

Tests: unit tests tb303/tr808/tr909 a_zero_length_faults_before_any_store and steps_past_the_16th_read_after_the_pattern; seq a_zero_length_step_ends_the_loop_and_keeps_the_last_tick; orb-cli render a_zero_length_pattern_warns; orb-player export_equal now 176 songs, 5 faulting (a mid-loop fault: the player is silent where the export repeats a chunk, so the two are compared before the faulting call and the export against the reference).

Test run (reproduce: ORB_THIRDPARTY_SONGS_DIR=~/rb-songs/songs ORB_THIRDPARTY_MODS_DIR=~/rb-mods/mods cargo test --workspace --no-fail-fast; ORB_CD_ISO not available here, its tests skip): 1308 passed, 2 failed, both in orb-cli thirdparty and both from the user's folders, not this change: mods (68 .rbm in the folder missing from tests/refs/thirdparty_mods.json, 4 differ from its SHA-256) and songs (1149 song files of the folder missing from tests/refs/thirdparty_songs.json; the 5343 listed songs all render equal to rbhost's hash). The manifests need regenerating for the current collection, a separate matter.
Corpus counts updated: corpus_golden diag 157, corpus_frame 157 + 8, corpus_effects doc 135 of 157, web_loopback 176, export_equal 176 (5 faulting), docs/building.md and AGENTS.md 176 export_equal entries. Re-run after the count edits: corpus_golden, corpus_frame, corpus_effects, web_loopback, export_equal, orb-cli render all pass.
cargo clippy --all-targets -- -D warnings: clean. cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings: clean. cargo +nightly fmt --all --check: clean.
No plugin state or parameter id changed.

Review round 1 (send back; the engine logic was accepted, the defects were in the text):
1. crates/orb-cli/src/render.rs: the module doc had a code fragment pasted into it by my perl edit of drums_playing; restored "//! Loading a song and rendering it to a file: ...". Checked the diff for other damage: none.
2. docs/song_json.md section 3: rewritten. orb matches ReBirth up to the end of the machine's live settings and plays zeros past them, where ReBirth reads its internal state (the old text claimed orb plays whatever follows and that D8 reads only the knobs).
3. tests/refs/MANIFEST.md: the 12 patlen entries were captured with tools/rbhost 05c2789 (rbhost.exe 0ff6909e2d61), the other diag entries with 7838f84 (13814eae2ebe). git diff 7838f84 05c2789 -- tools/rbhost: 13 files, +1921/-52. rbhost.c adds options only (--private-port, --dump-float, --mod-msg, --load-msg, --dump-samples, --live, --live-replies); the new tools are fit.py, hashcmp.py and thirdparty_songs.py; run.py gains mod and remote-dir handling; rbsmsg.py gains conversions of RBS 4.0 and 1.x songs and mod ids. Evidence that the default diag export is unchanged: tools/rbcorpus.py recapture diag with 05c2789 (all 6 permits of redc-win-run held, released after; locky list 6 available), 157 of 157 equal to their references, sha256 and rbcmp exit 0, the 145 older entries included. Disclosed: tool_change "task-337" on the 12 entries; tools/rbcorpus.py write_md has a header bullet that explains it, and a per-capture line ("157 references: 145 captured 2026-10-26 ... 7838f84; 12 captured 2026-12-01 ... 05c2789"); MANIFEST.md regenerated with tools/rbcorpus.py manifest (only those lines change).
4. Player after a fault: recorded as a player-side deviation in docs/song_load.md 4.6 (the orb bullet) and OB-8, and in a comment at the export_equal assertion.
5. gen_specs.py: a comment says why A1 moves to D8 (src303 writes A1). specs and .rbs regenerated byte-identical (git status unchanged).
6. The Testing section names the cause of the 2 thirdparty failures: the user's folders hold 1149 songs and 68 mods the manifests do not list, plus 4 changed mods; regenerating the manifests is separate work.
7. docs/song_load.md 4.6: the paragraph and the 17..255 bullet reflowed to 100 columns.
Ran after the fixes: cargo test -p orb-cli -p orb-engine -p orb-player: 522 passed, 0 failed, 2 ignored (no third-party or CD variables set, so thirdparty and the CD tests skip); cargo clippy --all-targets -- -D warnings and cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings: clean; cargo +nightly fmt --all --check: clean; python3 -m unittest discover -s tools -p '*_test.py': 72 OK (3 skipped).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
orb now plays a pattern of length 0 and the steps past the 16th as ReBirth 2.01 does, confirmed by rbhost on 12 new diag songs.

- Length 0: the step function's div (303 0x10025423, 808 0x10027713, 909 0x1002AB49) divides by zero before any store, before the bar-line latch and before the enabled check; the exception leaves the clock's step loop before the last tick is stored (0x1001F479), so every later block faults again and the export repeats its last written chunk (OB-8), or is all zeros from the start. orb: frame::Fault::PatternZeroLength (SongDevice::step returns frame::ZeroLength, Devices::step_all, Sequencer::tick returns Result), recorded by Engine::fault, warned by orb render. The real-time player is silent after a mid-loop fault where the export repeats a chunk (a player-side deviation, documented).
- Past the 16th: a step reads pattern + 2 + 6s (303) or + 12s (drums) with no bound: the next patterns (headers included, shifted), after pattern 31 the live parameter block (orb's live array, laid out as the DLL's), then zeros (task-339 option A, a deviation [G]: the original reads the panel's changed flags and run-time state there).
- orb render builds the drum machine when a played pattern has length 0 (even off) or, enabled, a length above 16.

Diag songs patlen0_303, patlen0_808_off, patlen0_909, patlen20_303/808/909, patlen255_303/808/909, patlen_live_303/808/909: rbhost renders captured into the corpus (tools/rbhost 05c2789, tool_change "task-337", disclosed in MANIFEST.md; that rbhost re-captured all 157 diag songs equal to their references); all 12 equal orb's renders. Before, main's orb differed on all 12. orb compare --set diag: 157 of 157 equal.

Docs: song_load.md 4.6 "The pattern length" (now [C] with rbhost, the step-loop and object layout facts), original_bugs.md OB-27 ([C]; the [G] of the length-0 effect confirmed) and OB-8, song_json.md section 3 (the length text), the diag README, MANIFEST.md, the corpus counts in building.md and AGENTS.md (176 export_equal entries).

Tests: see the notes (first run: cargo test --workspace with the third-party folders, 1308 pass, 2 fail from the user's folders holding songs and mods the thirdparty manifests do not list; after review round 1: cargo test -p orb-cli -p orb-engine -p orb-player 522 pass), clippy native and wasm32 orb-web clean, nightly fmt clean, tools Python tests OK.

Branch worktree-agent-a0b7b8416f72b59f7, one commit, rebased on main 4165f96, amended for review round 1.
<!-- SECTION:FINAL_SUMMARY:END -->
