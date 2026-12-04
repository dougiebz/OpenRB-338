---
id: TASK-308
title: >-
  Explain the exports after Initialize Song / Loop that match orb's render at no
  idle count
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-11-25T14:39:00Z'
updated_date: '2026-12-01T13:45:00Z'
labels:
  - engine
  - re
milestone: m-5
dependencies: []
references:
  - docs/song_load.md
  - docs/export_state.md
  - tests/songs/edit_init/README.md
priority: low
type: spike
ordinal: 279700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Why:** task-306 checked playback after the Edit menu's Initialize commands by exporting the loop in ReBirth 2.01 and comparing with orb's render of the song the original saved after the command (orb compare --idle-blocks N, N in steps of 16). One export matched: Initialize Loop on tests/songs/edit_init/init_loop.rbs, first session, at N 32752. Six did not match at any N searched:
- fresh sessions (one ReBirth start per export, the command about 4 s after the open, the export about 10 s after it), searched N 0..30000: Initialize Song on init_loop.rbs, Initialize Loop on init_zero.rbs (loop from bar 1), Initialize Song on init_zero.rbs;
- the first session (several songs opened one after the other in one ReBirth), searched N 0..60000: Initialize Song on init_loop.rbs, Initialize Loop and Initialize Song on init_zero.rbs.
In every failing case the first difference is at frame 66 (the first 303 sample of the loop), and in each the command changed the live 303 tune at the position (66 -> 70) while the matching one did not (its loop starts at bar 3, so the chase at position 0 changed nothing). The [G] explanation (docs/song_load.md section 14): the 303's oscillator phase runs free while idle and its increment depends on the tune, so the phase at the export depends on the idle time before and after the command, which a render of the saved file with one idle count cannot model. The saved files themselves equal orb's node for node, so the tracks are right; only this playback check is open.

**What to do:** confirm or refute the phase explanation, e.g. with an orb engine run that loads the song, renders N1 idle blocks, runs the command (Engine::init_song / init_loop), renders N2 more and then exports (orb_engine::frame::export::export without a reload), fitting (N1, N2) from the open, command and export times of fresh sessions. Or make a test song whose 303 tune is the same in the tracks and in the pattern copy, export after each command in fresh sessions and fit one N. If the explanation fails, find the real difference and fix it in orb.

**Acceptance criteria:**
- Each of the failing cases is explained with evidence (a fitted orb render equal to the export), or the difference is found and fixed in orb.
- docs/song_load.md section 14's open item is updated: [C] or the fix.

**The tools (committed in tests/songs/edit_init, see its README.md):**
- `tests/songs/edit_init/export.sh SONG loop|song OUT LOCAL_DIR`: one fresh ReBirth session on the test machine through rcs_client.py (doc-001; take all the permits of redc-win-run first: `locky acquire redc-win-run N --owner BRANCH --acquire-timeout 3600 --lease-timeout 1800`, then `locky release redc-win-run all --owner BRANCH`); prints the open and export times (the command runs about 3 s after the open, 4 s for Initialize Song with its alert) and the WAV's SHA-256. Example: `tests/songs/edit_init/export.sh init_zero.rbs song zero_song /tmp/edit_init`.
- `tests/songs/edit_init/fit.sh SAVED.rbs WAV [FROM TO STEP]`: `orb compare --idle-blocks N` from FROM to TO in steps of STEP (default 0 30000 16) against the original's save after the same command (`init_loop.after_init_song.rbs` and the like); needs `cargo build --release -p orb-cli`. Example: `tests/songs/edit_init/fit.sh init_zero.after_init_song.rbs /tmp/edit_init/zero_song.wav`.
- The reference WAVs are not committed; their SHA-256, session kind and the N range searched for each are the table in tests/songs/edit_init/README.md. The searches: fresh sessions N 0..30000 step 16, the first session N 0..60000 step 16. A check of the committed export.sh (Initialize Loop on init_loop.rbs, fresh) matched at N 6016.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each failing export of task-306 is explained with evidence (a fitted orb render equal to the export), or the difference is found and fixed in orb
- [x] #2 docs/song_load.md section 14's open item is updated: [C] or the fix
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Fetch the task-306 WAVs from the test machine (rb/t306, file reads only, no ReBirth session) and check their SHA-256 against tests/songs/edit_init/README.md.
2. Orb-only model, scratch harness (not committed): load the ORIGINAL song, activate, N1 idle blocks, Engine::init_song / init_loop, then export::export with N2 idle blocks; fit (N1, N2) against each WAV.
3. If it fits, find which engine state differs from a render of the saved file (dump the 303 state) and check the mechanism against the disassembly.
4. Commit: an orb-engine test (edit_init.rs) that renders the command model at the fitted counts and checks the README's SHA-256 of each of the 8 exports (no external input), and that the saved-file render at the same total differs; docs/song_load.md section 14 (the [G] refuted, the [C] cause), docs/export_state.md 7.2 and initial_investigation.md (the smoother's history-dependent fixed point), the README table (fitted counts).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-aab2f6bafb692d9f4

Evidence (2026-12-01):
- The 8 WAVs of task-306 are still on the test machine in rb/t306 (check_loop, f_loop_song, f_zero_loop, f_zero_song, init_*.after_init_*.wav); fetched with rcs_client.py get (no ReBirth session, no permits needed); all 8 SHA-256 equal the README table.
- Scratch harness crates/orb-engine/examples/t308.rs (deleted before the commit): load SONG, activate (ReplacesCurrent, not playing), render_idle N1, the command, export(range, N2). Validated: the saved after_init_loop file with no command at N1 6016, N2 0 equals check_loop.wav.
- Fits (N1 = 2064 fixed, N2 swept in steps of 16; all EQUAL, byte for byte):
  fresh Initialize Song on init_zero.rbs (f_zero_song, 125306fd): N2 5344, total 7408 (10.7 s)
  fresh Initialize Song on init_loop.rbs (f_loop_song, 74b16a92): N2 5328, total 7392
  fresh Initialize Loop on init_zero.rbs (f_zero_loop, 45a49359): N2 4496, total 6560
  first session Initialize Loop on init_loop.rbs (4c900d18): N2 30688, total 32752 (as before)
  first session Initialize Song on init_loop.rbs (49726aa7): N2 24768, total 26832
  first session Initialize Loop on init_zero.rbs (fe18178a): N2 8784, total 10848
  first session Initialize Song on init_zero.rbs (efa0b9d2): N2 9920, total 11984
- The split hardly matters: f_zero_song at total 7408 is EQUAL for every N1 in 32..4096 (16 differs at frame 15548, 0 at frame 93; N2 below about 1500 differs too). So the [G] of song_load section 14 (303 phase increment depends on Tune) is refuted: the idle phase increment is PITCH[+0xCB4 >> 4] (0x1002499E), the glided pitch, 0 before any note; Tune enters only at note-on (target +0xCB0). orb's own model also gives the same output for any split.
- Failed hypothesis 1 (task-306): the 303 phase. Refuted as above (phase equal in both dumps, -1.0338636e-1 at the export).
- Real cause: the 303 cutoff smoother +0xCC0/+0xCC4 (0x100248E7..0x10024965: cs = (flt_10124710*cs1 + cut*flt_10124714) - flt_1012470C*cs2, old cs1 moved to cs2 at 0x1002495F, new cs1 stored f32 by fstp dword at 0x10024965). With f32 rounding of cs1 every block it stops at a fixed point cs1 = cs2 inside a dead band of 209 consecutive f32 values around the exact target (cutoff 33: 5.3534067e-1..5.3535306e-1, exact 5.35346874e-1; cutoff 65 the same count). Which point it stops at depends on where it came from.
  State dump after Initialize Song on init_zero.rbs (303-1 cutoff 65 in the track, 33 in the pattern copy): live command at N1 2064: before the command cs settles at 6.084222e-1 (cutoff 65), after it falls to 5.3535235e-1; the saved file's load starts at 0.5 (ctor) and stops at 5.353414e-1. Every other 303 field (phase, filter, amp, coefficients, pitch) is equal. The cutoff smoother feeds the filter cutoff of the first note, hence the first difference at frame 66 (the loop's first 303 sample).
  The matching case (Initialize Loop on init_loop.rbs) changes no live value at position 0 (loop at bar 3), so the smoother has the same history in the original and in a load of the saved file.
- orb's command at N1 = 0 equals orb's render of the saved file (both start at 0.5), so 'render the saved file at one N' cannot model a command made after the song idled with other cutoff values.

- Smoother dead band computed with orb's tables (tb303_smoother a 1.9343203, g 4.781001e-3, b2 0.9391014; cut = v*0.0022834645669291337 + 0.46): f32 x with f32((a*x + cut*g) - b2*x) == x, cutoff 33: 209 points 5.3534067e-1..5.3535306e-1 (exact target 5.35346874e-1); cutoff 65: 209 points 6.0841054e-1..6.0842294e-1.
- Disassembly checked (copy of ReBirth.dll.i64, read-only, closed save=false, copy deleted): sub_100248C4 0x100248E7..0x10024965: fild cutoff byte +0xC7F, fmul dbl_10153BE8, fadd dbl_10153BF0; flt_10124710 * [+0xCC0]; flt_1012470C * [+0xCC4]; fmul flt_10124714; faddp; fsubp; old +0xCC0 moved to +0xCC4 (mov at 0x1002495F); fstp dword [+0xCC0] at 0x10024965. The pitch glide +0xCB4 = (11*old + target +0xCB0)/12 at 0x100248D3..0x10024940, no Tune.
- The first difference between the live-command export and the saved-file render at the same total is frame 83 (first session) or 93 (fresh), in the loop's first 303 note; 66 against the WAV in task-306.
- Committed: crates/orb-engine/tests/edit_init.rs the_exports_are_the_command_made_live (renders each of the 8 exports with the command live, N1 2064, and checks the full SHA-256 of README; and that the saved file at the same total differs except for Initialize Loop on init_loop.rbs). Docs: song_load.md section 14 (open item replaced by the [C] cause, the [G] refuted), export_state.md 7.2 (a [C] note on the smoother), initial_investigation.md idle-state table row, tests/songs/edit_init/README.md (N2 column).
- No test machine session was needed (no permits taken): the WAVs were still on the machine.
- Reproduce: cargo test --release -p orb-engine --test edit_init the_exports_are_the_command_made_live
- Checks: cargo +nightly fmt --all --check clean; cargo clippy --all-targets -- -D warnings clean; cargo test --workspace: 1302 passed, 0 failed, 6 ignored (131 test binaries, corpus_golden included). No engine source changed (the scratch debug hooks in tb303.rs and frame/mod.rs were reverted, the example deleted), so the corpus is unchanged.

Review round 1 (merge with fixes, 2026-12-01):
1. edit_init.rs: the two renders' lengths are asserted equal before the zip comparison.
2. docs/export_state.md 7.2 table row: the [G] settles of +0xCC0/+0xCC4 now carries the [C] of task-308 (one of the f32 fixed points of a dead band, which one by history).
3. docs/export_state.md 7.2 note: 'settles within about 1500 blocks' reworded to what was measured: orb's state, printed at blocks 16, 32, 48, 64 and every 1024 after the change, was settled from block 1024 on (the exact block not measured); an export with N2 below about 1500 differs (N2 1000: frame 4220, 1408: frame 9584, at total 7408).
4. Disassembly check (a read-only copy of ReBirth.dll.i64, closed save=false, copy and working files deleted):
   - 0x1002499E: mov eax, flt_10125364[eax*4], where eax is the glided pitch stored to +0xCB4 at 0x10024940 ((11*[+0xCB4] + [+0xCB0]) / 12, lea/div at 0x100248D3..0x10024936), shifted by shr eax, 4 at 0x10024983. No Tune read on that path.
   - 0x10023EBF (note-on sub_10023CD0): mov [ebx+0CB0h], edx, with edx = ((word_10033F90[[ebx+0C7Eh] >> 2] << 6) + (note semitones << 6) + 0xC00) << 4 (0x10023E88..0x10023EBC). [ebx+0C7Eh] is live byte 2, Tune: the note-on reads Tune only here, into the target pitch +0xCB0 (copied to +0xCB4 when not sliding, 0x10023EC9..0x10023ECF).
5. Subject changed to docs,tests:.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Explained, no orb fix needed. All eight task-306 exports of the loop after Initialize Song / Initialize Loop equal orb, byte for byte, when orb runs the command live: the original song loaded and activated, N1 = 2064 idle blocks, Engine::init_song / init_loop, then export after N2 more (first session: 30688, 24768, 8784, 9920; fresh: 5328, 4496, 5344, and 3952 for the export.sh check). The new test crates/orb-engine/tests/edit_init.rs the_exports_are_the_command_made_live checks each export's full SHA-256 from tests/songs/edit_init/README.md. It needs no external input.

The cause is the 303 cutoff smoother +0xCC0/+0xCC4 (0x100248E7..0x10024965, cs1 stored as f32 at 0x10024965). It settles on one of a dead band of 209 f32 fixed points around its target, and which point depends on its history. A load of the saved file comes from 0.5 and stops at 0.5353414. The original idled at the old cutoff 65 (0.6084222), then the command set cutoff 33, and the smoother stopped at 0.53535235. Every other 303 field is equal. So no single idle count makes the saved file match. Once the smoother settles, the split between N1 and N2 does not matter (N1 32..4096 all equal).

The [G] phase explanation is refuted. The idle phase increment is PITCH[+0xCB4 >> 4] (0x1002499E), and Tune only enters the note-on target +0xCB0.

Docs: song_load.md section 14 (the open item is now [C]), export_state.md 7.2, initial_investigation.md idle table, README N2 column.

No test machine session was needed: the WAVs were still in rb/t306.

Tests: fmt check and clippy are clean; cargo test --workspace: 1302 passed, 0 failed, 6 ignored. After review round 1 (length check, export_state wording, the 0x1002499E / 0x10023EBF disassembly check in the notes): cargo test -p orb-engine --test edit_init 6 passed; clippy and nightly fmt clean.

Branch worktree-agent-aab2f6bafb692d9f4, one commit.
<!-- SECTION:FINAL_SUMMARY:END -->
