---
id: TASK-341
title: 'engine: song-file bytes above their range panic in table lookups'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-11-30T12:30:00Z'
updated_date: '2026-12-01T15:31:00Z'
labels:
  - engine
  - re
milestone: m-5
dependencies:
  - TASK-340
references:
  - docs/original_bugs.md
  - task-335
  - crates/orb-engine/src/tr808.rs
  - crates/orb-engine/src/tr909.rs
  - crates/orb-engine/src/frame/mod.rs
  - crates/orb-engine/src/tb303.rs
priority: low
type: bug
ordinal: 310700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: a crafted .rbs whose pattern-mode chunk bytes are above their range (a knob of 128..255, a pattern number of 32..255) makes orb panic in a table lookup, found by task-335's probe (see its notes for every site, its address in the DLL and what the original reads). The original reads past its tables with no bound. task-335 fixed only the 303 pitch and tune reads.

The panicking sites in crates/orb-engine: tb303.rs pattern(), interpolate() and process_vintage() (resonance); tr808.rs pattern(), TR808_TONE, TR808_DECAY, TR808_SD_SAMPLE; tr909.rs pattern(), TR909_BD_ATTACK, dt(), TR909_SD_SAMPLE; frame/mod.rs the mixer's PAN[level][pan], T[send], T[level], T[master].

What to do: apply the rule the Decide task picks (clamp, or model the original's read where orb knows the memory and zeros elsewhere). Re-read each site's instruction in the disassembly (addresses in docs/original_bugs.md and the notes), add a test that renders a song with each such byte at 128 and 255 without a panic, and record each in docs/original_bugs.md (one entry per device or one shared entry) and its home document. The pattern number past 31 may go with task-337's object model if that task is not done yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test renders a song with each listed byte at 128 and at 255 without a panic, with the behavior task-340 picks
- [x] #2 Each site's original read is re-read in the disassembly and recorded with addresses in docs/original_bugs.md and its home document
- [x] #3 The corpus golden test, cargo test --workspace and clippy pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Re-run task-335's probe (crafted songs, one chunk byte at 128 and 255 per render, catch_unwind) on main after task-337 to list what still panics.
2. Re-read each site's instruction in a read-only copy of ReBirth.dll.i64 (idalib, closed with save=false): the 303 resonance rows, the 808/909 tone, decay, attack, snare and tom tables, the mixer's PAN and T, the three step functions' pattern-header read.
3. task-340 B for the pattern number: the header of a pattern 32..255 through object_byte (task-337's model: the 32 patterns, the live block, zeros), also for the plugin gate's gate_arm, which sliced pattern() and would panic.
4. task-340 A for the knobs: clamp the byte to 127 at each lookup (tb303 interpolate rf and the Vintage row; 808 TONE8, DEC16, SD, T808; 909 C8, DT, SD, T909; mixer level, pan, send, master). Other uses of the bytes (the 303 resonance's non-table arithmetic) stay unclamped.
5. Tests: integration test crates/orb-engine/tests/byte_overrun.rs (each knob at 128 and 255 renders as at 127; resonance renders without a panic; pattern 32 plays the live block, 128 and 255 fault PatternZeroLength), unit tests of header() per device.
6. Docs: original_bugs.md OB-29 (one shared entry), home documents initial_investigation.md (mixer section 3/4, 6.2/6.3, 7) and song_load.md 4.6/section 8, song_json.md's knob sentence kept user-facing.
7. cargo test --workspace (corpus_golden, export_equal), clippy native and wasm32 orb-web, nightly fmt.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30, from task-335's review: also check the 808 and 909 tom tune index (tom_step[tune & 127] in tr808.rs and tr909.rs). orb masks the index, so it cannot panic, but whether the original masks it too or reads past the table is not checked. Treat it like the other sites under task-340's decision.

Branch: worktree-agent-aa9717549755b7114 (worktree .claude/worktrees/agent-aa9717549755b7114), rebased on local main 9822947 (task-337 ca7e3b1 included).

Probe before the fix (task-335's method: a throwaway crates/orb-engine/tests/probe_tmp.rs, not committed; rbs::Song::empty with every device playing, effects at 64, mixer levels 100, send 50; one byte at 128 and 255 per render, catch_unwind; both sound models). On 9822947 (task-337 merged) it panicked for: 303 resonance (tb303.rs interpolate l+1 and process_vintage FILT[reso >> 4]); 808 params 4, 5, 7, 24, 25 (TR808_TONE, TR808_DECAY, TR808_SD_SAMPLE); 909 params 5, 6, 8, 13, 19, 23, 24 (TR909_BD_ATTACK, dt(), TR909_SD_SAMPLE); mixer master, level, pan, send of all four channels (frame/mod.rs PAN, T). The pattern bytes (303, 808, 909 param 1) no longer panicked in the step: task-337 reads the header through object_byte. The plugin gate's gate_arm still sliced pattern(cur_pattern) (a panic if the gate latched a pattern above 31).

Disassembly (read-only copy of ReBirth.dll.i64 through idalib, closed save=false, copy deleted). Every read is a byte move, a shift or multiply, then the table load; no cmp:
- 303 pattern: sub_100253A0 0x100253BA mov bl,[ebp+0C94h]; ebx = p*49, header at [ebp+ebx*2+3Ch] (0x100253D0 shuffle, 0x10025409 length).
- 808 pattern: sub_10027690 0x100276AA mov bl,[esi+18D0h]; p*97*2 at +0x50 (0x100276C0). 909: sub_1002AAC0 0x1002AADA mov bl,[ebp+18D3h]; header at +0x51 (0x1002AAF0).
- 303 resonance: sub_10023800 0x1002386C row = (u16)fistp(rf*7), 0x10023875..0x10023883 rows l+1 and l << 11, 0x10023892/0x10023899/0x100238A0 FILT loads. Vintage sub_10023F10: 0x10023F42 mov dl,[ebp+0C80h] (reso), 0x10024019 mov esi,ecx, 0x1002401B shr esi,4, 0x10024192 shl eax,0Bh, 0x100241E1 fld flt_1012B364[eax*8].
- 808 sub_1002A0B4: tone 0x1002A15C shl eax,3 / 0x1002A165 sar eax,7, 0x1002A171 fld TONE8[eax*4]; decay 0x1002A168 shl edx,4 / 0x1002A181 sar edx,7, 0x1002A18A DEC16[edx*4]. Snare sub_1002A1E4: 0x1002A249 lea edx,[edx+edx*4], 0x1002A25A sar edx,7, 0x1002A268 movsx edx, word_10034090[edx*2]. Tom sub_1002A004: 0x1002A066 mov al,[arg_4], 0x1002A070 mov dl, byte ptr word_1014CBD8[eax*2] (unmasked). T808 built for 128 entries (sub_10026F70 0x10027133 cmp ebx,80h).
- 909: bass sub_1002DB24 0x1002DBBC shl edx,3 / sar edx,7, 0x1002DBC8 fld flt_10034264[edx*4]; decay 0x1002DBF6 shl ebx,4 / sar ebx,7, 0x1002DC00 DT. Snare sub_1002DC54 0x1002DCB5 lea, 0x1002DCBE sar edx,7, 0x1002DCCD movsx SD[edx*2]. Pitched sub_1002DA24: decay 0x1002DACF/0x1002DAD4, 0x1002DADD DT; tune 0x1002DAE6 mov al,[arg_8], 0x1002DAFB mov dx, word_1014E54C[eax*2] (unmasked). Simple sub_1002D8B4 0x1002D8D2/0x1002D8D7, 0x1002D8E3 DT. T909 128 entries (sub_1002A380 0x1002A542 cmp eax,80h), DT right after it at 0x1014E64C (0x1002A56B).
- Mixer sub_10012C14: 0x10012C7F level (0 when disabled), 0x10012C89 pan, 0x10012C9A shl eax,7, 0x10012C9D add edx,eax, 0x10012CA7/0x10012CB5 PAN, 0x10012CCD T[lev], 0x10012CCA/0x10012CD4 T[send], Vintage 0x10012CF2/0x10012D00, 0x10012D1A T[lev] (meter), master 0x100130DD mov dl,[esi] / 0x100130DF fmul T[edx*4]. sub_100046B0 is the PAN/T builder (0x100047D1), not a lookup.
- Not a table site: the 909 bass tune's sample slot (0x1002DB3E..0x1002DB5E, [ecx + (tune/32)*4 + 64h]): 128..255 reads slots 29..32 (sd1..sd4), the same slot numbers orb's sample() takes, so it neither panics nor needs the clamp. Left as is, recorded in OB-29.

Changes (task-340): pattern number modeled (B): header(p) via object_byte in all three devices, used by gate_arm; pattern() is cfg(test) now. Knobs clamped to 127 at the lookup (A): tb303.rs rf and the Vintage row (the resonance's other uses, the accent 0x... line 473, RESO_20 and RESO_VINTAGE, keep the raw byte, as only the lookups are clamped); tr808.rs TONE8, DEC16, SD, T808 (was & 127, a wrap the original does not do); tr909.rs dt(), C8, SD, T909 (was & 127); frame/mod.rs level, pan, send, master.

Probe after the fix: 0 panics over the same set (both sound models).
Hypothesis checked and dropped: that the 303 resonance at 128 could render as 127 with the clamp at the lookup only: it cannot, the byte also scales the accent, the 2.0 cutoff slope and the Vintage feedback with no table; the test asserts only no panic there.

Correction to the note above: the resonance's unclamped non-table uses are tb303.rs note_on (the accent level, `live[RESONANCE] * ACC_RESO_SCALE`), process_20 (`r = reso * RESO_20`, the cutoff slope) and process_vintage (`r = reso * RESO_VINTAGE`).

Results: probe 0 panics after the fix. New tests: crates/orb-engine/tests/byte_overrun.rs (knobs_above_127_play_as_127: 26 knob bytes at 128 and 255 render sample for sample as at 127, both sound models; resonance_above_127_plays; pattern_numbers_past_31_read_after_the_patterns: pattern 32 plays the live block, 128 and 255 fault PatternZeroLength with that device and pattern), and the unit tests tb303/tr808/tr909 tests::pattern_numbers_past_31_read_after_the_patterns (header(32) = live[0..2], header(33/128/255) = [0, 0] and step Err(ZeroLength)).
cargo test --workspace (no ORB_* variables set): 132 binaries, 1316 passed, 0 failed, 6 ignored; corpus_golden 4 passed (diag, app, shipped all equal), export_equal passed. cargo clippy --all-targets -D warnings clean; cargo clippy -p orb-web --target wasm32-unknown-unknown -D warnings clean; cargo +nightly fmt --all --check clean.

Review round 1 (send back):
- Blocking, fixed: docs/song_json.md's knob sentence said orb plays a knob above 127 "as 127", which is false for the 303 resonance (only its table lookups are clamped). It now says orb clamps a knob above 127 to 127 where ReBirth would read past its tables, but the 303's resonance still uses the raw value elsewhere, so it sounds slightly different from 127.
- Non-blocking, added: byte_overrun.rs bass_tune_above_127_plays, the 909 bass tune (param 4) at 128 and 255 in both sound models renders without a panic or fault and is not silent (not clamped: the sample slot 25 + tune/32, 0x1002DB5E).
Ran after the fix: cargo test -p orb-engine --test byte_overrun 4 passed; cargo test -p orb-cli --test songjson 17 passed; cargo clippy --all-targets -D warnings and cargo clippy -p orb-web --target wasm32-unknown-unknown -D warnings clean; cargo +nightly fmt --all --check clean. The full workspace run (1316 passed) is from before this round.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A song file's chunk bytes above their range no longer panic orb's table lookups. Applied task-340 (decided 2026-11-30):
- Pattern number 32..255 (303, 808, 909): modeled (option B). The step functions read the header with no bound (303 0x100253BA, 808 0x100276AA, 909 0x1002AADA); orb reads it through object_byte (new header(), also used by the plugin gate's gate_arm, which sliced pattern() and could panic). Pattern 32 plays from the live block; 33..255 read zeros past it (task-339 A) and fault PatternZeroLength as the original's divide by a length of 0 would.
- Knob bytes: clamped to 127 at the lookup (option A): the 303 resonance rows (2.0 sub_10023800 0x10023892, Vintage 0x1002401B/0x100241E1; the byte's non-table uses stay raw), the 808 TONE8 0x1002A171, DEC16 0x1002A18A, SD 0x1002A268, T808 tom tune 0x1002A070, the 909 C8 0x1002DBC8, DT 0x1002D8E3/0x1002DADD/0x1002DC00, SD 0x1002DCCD, T909 tom/cymbal tune 0x1002DAFB, and the mixer's PAN[level*128 + pan] 0x10012CA7, T[level] 0x10012CCD/0x10012D1A, T[send] 0x10012CD4, T[master] 0x100130DF. The tom tune, masked & 127 before (a wrap the original does not do), is clamped too. The 909 bass tune's sample slot (0x1002DB5E) already reads what the original reads and is unchanged.
Docs: docs/original_bugs.md OB-29 (one shared entry with every address), docs/song_load.md 4.6 ("The pattern number") and section 8, docs/initial_investigation.md sections 4 (mixer), 6.2/6.3 (resonance rows), 7 (drum tables), docs/song_json.md's knob sentence (user-facing).
Tests: crates/orb-engine/tests/byte_overrun.rs (3 tests) and three unit tests. cargo test --workspace 1316 passed, 0 failed, 6 ignored (corpus_golden and export_equal pass: the corpus is unchanged); clippy native and wasm32 orb-web clean; nightly fmt clean.
Branch worktree-agent-aa9717549755b7114, one commit (engine: clamp knob bytes, read pattern numbers past 31 as the DLL).
<!-- SECTION:FINAL_SUMMARY:END -->
