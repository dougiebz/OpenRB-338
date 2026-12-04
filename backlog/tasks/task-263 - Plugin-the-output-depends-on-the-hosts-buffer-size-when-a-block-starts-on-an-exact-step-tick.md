---
id: TASK-263
title: >-
  Plugin: the output depends on the host's buffer size when a block starts on an
  exact step tick
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-11-21T09:18:00Z'
updated_date: '2026-12-03T07:27:00Z'
labels:
  - player
  - tests
milestone: m-7
dependencies:
  - TASK-244
references:
  - crates/orb-plugin/src/core.rs
  - docs/plugin.md
  - crates/orb-plugin/tests/reaper/cases.rs
priority: medium
type: bug
ordinal: 250600
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Why.** task-244's REAPER test found that the plugin's output is not a function of the host's timeline alone. The host's tick at the start of engine block m is m * tempo * 512 / 110250 (tempo in BPM). At 125 BPM it is exactly 768 (bar 2) at block 1323. `Engine::sync` (crates/orb-plugin/src/core.rs) extrapolates the host's position from the record of the host call in force: beats = p + (h - start) * bpm / 60 / rate, then tick = beats * 192. Depending on where that call started, the tick at block 1323 comes out as 768.0 or as 767.9999999999999 (scratch computation, same f64 order: at 48 kHz, h = 92160, calls of 128, 256, 512, 1024, 2048 frames give either value by start). From that bar line on the output differs. docs/plugin.md section 4 claims the output does not depend on the buffer sizes; that holds only away from such exact ticks.

**Evidence (in-process, through `Core::process_with`, the host rolling from beat 0 at 125 BPM):**
- Latch Pattern Mode, full_mix, 48 kHz: calls of 256 and 512 frames differ from output frame 92161 (1.92 s) to the end, up to 0.16. REAPER 7.86's render matched calls of 1, 32, 256 and 1024 frames (VST3), and its CLAP render matched none of these exactly from bar 3 on.
- Note mode, 808_accent_level127 with the PCF on the 808 (wave 0), its drag-out clip, 44.1 kHz: calls of 64 and 1024 frames differ from frame 84608, up to 0.12 (the note-mode clock's PCF step, task-242).
- task-244's test avoids it with 120 BPM (the first block on a whole tick that is a multiple of 24 is 11025, 16 s), see docs/plugin.md 7.1.

**What to do.** Make the per-block host tick independent of the call it is extrapolated from at exact ticks, for example by computing the block's position from a call-independent quantity, or by snapping a tick within a tiny epsilon of an integer. This is a behavior change of the plugin's sync, so keep sync.rs, timing.rs, note_clock.rs and gate_mode.rs passing and add a test. Decide whether the fix belongs in the plugin or is acceptable as is; if it needs a product decision, open a Decide: task.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test in crates/orb-plugin/tests/timing.rs plays full_mix in Latch Pattern Mode at 48 kHz and 125 BPM in calls of 64, 256, 512 and 1024 frames and gets the same output for all
- [x] #2 A test in crates/orb-plugin/tests/note_clock.rs plays note mode with the 808's drag-out clip and the PCF at 44.1 kHz and 125 BPM in calls of 64 and 1024 frames and gets the same output for both
- [x] #3 docs/plugin.md section 4's buffer-size claim and section 7.1's note are updated
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Reproduce: the two AC tests (timing.rs Latch full_mix 48 kHz 125 BPM, calls of 64/256/512/1024; note_clock.rs note mode 808 drag-out + PCF 44.1 kHz 125 BPM, calls of 64/1024) fail on main.
2. Root cause: Engine::sync (core.rs) and FxCore::begin_block (fx.rs) extrapolate the block's beat from the record of the call in force, p + (h - start) * bpm / 60 / rate. The host's p is itself a rounded f64 that differs by call start, so the sum lands on either side of an exact tick (768 vs 767.9999999999999) by call.
3. Fix (exact, no snapping of the value): extrapolate from an anchor, the first record of a run of records that agree with each other. A record continues the anchor's run when the bpm is the same and its position equals the anchor's extrapolation to its start within a thousandth of a host frame (a seek, a loop or a tempo change re-anchors, as does a stop or a missing position). The block's beat is then the anchor's p + (h - anchor.start) * bpm / 60 / rate: the same f64 operations in the same order as now, from a record that does not depend on how the host splits its calls. While the anchor is the current record (the first call of a run) the value is bit-identical to now. A shared helper in core.rs, used by both the instrument and the effect plugins (fx.rs has the same extrapolation).
4. Tests: the two AC tests, a unit test of the anchor helper (re-anchoring on a seek, a tempo change, a stop), an fx test with buffer sizes at 125 BPM if the effects show the issue.
5. Docs: plugin.md section 4 (buffer-size claim, the anchor rule), 8.2 / 14 where the extrapolation is described, 7.1's 120 BPM note.
6. fmt, clippy, cargo test --workspace, the REAPER tests (ORB_REAPER, --test-threads 1).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a1ad900fb00edda83

Reproduced on 9aba085 with the new tests before the fix:
- timing.rs buffer_sizes_give_the_same_output_on_an_exact_tick (full_mix, Latch, 48 kHz, 125 BPM, host rolling from beat 0, calls of 64 vs 256): first difference at interleaved sample 184322 (output frame 92161), as the description says.
- note_clock.rs buffer_sizes_give_the_same_note_clock_on_an_exact_tick (808_accent_level127, PCF on the 808 wave 0, drag-out notes, 44.1 kHz, 125 BPM, calls of 64 vs 1024): diff (first frame 84672, 17817 frames differ, max 0.1243).
- The effect plugins have it too: fx.rs buffer_sizes_give_the_same_pcf_steps_on_an_exact_tick (PCF effect wave 0, 125 BPM, 44.1 kHz): calls of 1024 differ from calls of 64 from frame 84672 (0.0428 vs 0.0430). FxCore::begin_block extrapolates p + (h - call.start) * bpm / 60 / rate from the current call, so block 1322's tick plus the advance (exactly 768 = 1323 * 256/441) lands on either side.

Root cause: each call's position p is the host's own rounded f64, which differs from the extrapolation of an earlier call by an ULP or two; extrapolating the block's beat from the call in force therefore depends on where that call started, and at an exact tick the f64 lands on 768.0 or 767.9999999999999 (trunc 768 or 767: the step sounds in one block or the next).

Fix (no snapping, the value is not changed by an epsilon): HostClock in crates/orb-plugin/src/core.rs, used by Engine::sync and FxCore::begin_block. It extrapolates from an anchor, the first call of a run of calls that agree: same bpm, anchor.start <= start, |anchor extrapolated to the call's start - p| <= 1e-3 host frames in beats (ANCHOR_TOLERANCE_FRAMES * bpm / 60 / rate). Otherwise the call is the new anchor; a stop or a missing position resets it. The expression is the same p + (h - start) * bpm / 60 / rate in the same order, from the anchor's start and p; when the anchor is the call in force the value is bit-identical to before. The tolerance only decides whether a call continues the run (a seek is at least a frame; rounding is ~1e-12 frames); it never moves a position, so it is not a product choice about honoring the host's fractional position: a host whose positions disagree by more re-anchors on each call, exactly the old behavior.

Bit-identity outside exact ticks: a scratch test (not committed) hashed 133 renders with the old and the new core.rs/fx.rs: the instrument (full_mix, PCF on, Latch / Note / Gate) at 44.1/48/96 kHz, 120 BPM from 0, 133.5 BPM from beat 3.3, 97.3 BPM from 1.7, 140 BPM from 0, 125 BPM from 0, calls of 1, 64, 333, 512, 1024; and the PCF effect, calls of 1, 64, 333, 1024. Only 6 hashes changed, all at 125 BPM from 0 (instrument Latch 44.1 kHz calls 333/1024, 48 kHz calls 1/1024; fx 44.1 kHz calls 333/1024), exactly the ones that had differed from the other call sizes of their case; after the fix every case has one hash for all call sizes (before: 3 cases had 2).

Unit tests (core.rs): the_block_tick_does_not_depend_on_the_calls (48 kHz, 125 BPM, h = 92160, calls of 128..2048: anchor gives 768.0 for all; the call-in-force extrapolation gives both 768.0 and 767.9999999999999), a_jump_a_tempo_change_or_a_stop_reanchors.

Results after the fix (branch on 9aba085, main unchanged, no rebase needed):
- The three new tests pass: timing.rs buffer_sizes_give_the_same_output_on_an_exact_tick (calls of 64, 256, 512, 1024 equal), note_clock.rs buffer_sizes_give_the_same_note_clock_on_an_exact_tick (64 vs 1024: diff (None, 0, 0.0)), fx.rs buffer_sizes_give_the_same_pcf_steps_on_an_exact_tick (44.1 and 48 kHz, calls of 64, 256, 512, 1024).
- sync.rs 10, timing.rs 6, note_clock.rs 10, gate_mode.rs 13, fx.rs 9 pass unchanged.
- cargo test --workspace: 1368 passed, 0 failed, 8 ignored.
- REAPER: ORB_REAPER=/Applications/REAPER.app/Contents/MacOS/REAPER cargo test -p orb-plugin --test reaper -- --test-threads 1: 7 passed (218.7 s), none skipped; no REAPER left running.
- cargo +nightly fmt --all --check clean; cargo clippy --all-targets -- -D warnings clean. cargo doc of orb-plugin with -D warnings shows only the existing errors of drag.rs and editor.rs, none from this change.
- The REAPER fixtures stay at 120 BPM (no re-render needed); docs/plugin.md 7.1 now says why 120 BPM was chosen and that the issue is fixed.

Review round 1 (send back; the code was found sound, the fixes are to the docs and the task record):
1. Frame number: docs/plugin.md 7.1 and the note_clock.rs test comment said "frame 84608" (the original task text). They now say output frame 84672, as measured here and as the commit message says. 84608 = 84672 - 64 is presumably the engine frame, one block earlier than the output frame.
2. Overclaim: docs/plugin.md section 4 and 8.2's anchor bullet now state the limit. The buffer-size independence holds for a host whose positions lie on a constant-tempo line to within a thousandth of a host frame. A host with coarser or jittered positions starts a new run at every call, and at an exact tick its output still depends on the call sizes, as before.
3. The 14.1 PCF paragraph (docs/plugin.md, the long line) reflowed to 100 columns.
4. Assignee set to @agent-complex.
Rerun: nightly fmt check clean; cargo test -p orb-plugin results are in the commit message.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The plugin's host position no longer depends on how the host splits its calls (branch worktree-agent-a1ad900fb00edda83, one commit on 9aba085).

Root cause: Engine::sync (crates/orb-plugin/src/core.rs) and the effect plugins' FxCore::begin_block (crates/orb-plugin/src/fx.rs) extrapolated each block's beat from the call in force, p + (h - start) * bpm / 60 / rate. Each call's p is the host's own rounded f64, so at an exact tick (125 BPM: tick 768 at block 1323) the result was 768.0 or 767.9999999999999 by where that call started, and the step sounded a block apart. The effect plugins had the same defect (PCF effect, 44.1 kHz, calls of 1024 vs 64 differed from frame 84672).

Fix: HostClock (core.rs), shared by both. It extrapolates with the same f64 expression, in the same order, from an anchor: the first call of a run of calls with the same tempo whose positions agree with the anchor's extrapolation within a thousandth of a host frame. A seek, a loop jump, a tempo change or a start begins a new anchor. A stop or a missing position ends the run. The value is never snapped. The tolerance only decides whether a call continues the run, so no product decision was needed. 133 in-process renders hashed before and after: only the 6 renders at 125 BPM that had depended on the call size changed; every other case is bit for bit as before.

Tests: new timing.rs, note_clock.rs and fx.rs tests at 125 BPM, and two HostClock unit tests. cargo test --workspace: 1368 passed, 0 failed. REAPER tests (ORB_REAPER, --test-threads 1): 7 passed. fmt and clippy are clean. Docs: plugin.md sections 4, 7.1, 8.2 and 14.1.
<!-- SECTION:FINAL_SUMMARY:END -->
