---
id: TASK-348
title: 'orb info: bars as song positions, as in song-json'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-12-01T09:22:00Z'
updated_date: '2026-12-01T12:29:00Z'
labels:
  - cli
  - ui
milestone: m-6
dependencies: []
references:
  - crates/orb-cli/src/info.rs
priority: low
type: enhancement
ordinal: 317700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: a test agent composing from `orb help composing` (2026-12-01) found that orb info mixes bar conventions. The text says "Loop: on, start bar 0, 88 bars" (counted from 0) next to "Last event: bar 87" (counted from 1). The JSON has the same mix: loop_start_bar counts from 0, last_event_bar from 1. The song JSON format (orb help song-json) and ReBirth's display use song positions counted from 1, as strings "bar.step" ("1.1", "89.1").

Decided by the user, 2026-12-01:
1. Text output (orb info and the UI's File > Info, which share crates/orb-cli/src/info.rs): show bars as song positions, the same as song-json. For example "Loop: on, 1.1 to 89.1 (88 bars)" and "Last event: 87.4" (bar.step of the latest track event).
2. orb info --json: add loop_start and loop_end (the loop as song-json positions, loop_end exclusive as song-json's "end") and last_event (its position, null when there are none). Drop loop_start_bar and last_event_bar. Keep loop_bars (a length, no base) and last_event_tick. Dropping the two keys is the user's decision, even though they shipped in v2026.1126.0917; add no compatibility alias.
3. The web index (orb web-index, crates/orb-cli/src/webindex.rs) has columns last_event_bar and loop_start_bar. No web app version reads them: checked 2026-12-01 in crates/orb-ui/src/collection.rs, both the current reader and the one before e09ce14, which read columns by name. Drop both columns. Check against task-346 (index-v2.json; index.json kept in format 1 for deployed apps), so the format 1 index the old apps read stays as it is, or verify that the old reader tolerates the missing columns. Update docs/web.md's index column list.
4. Internal names: the Rust field and function last_event_bar (orb-cli info.rs SongFacts, orb-ui info.rs SongInfo, the UI tests) may stay or be renamed to fit. What matters is what is printed and the JSON keys.
5. Update orb info --help (crates/orb-cli/src/main.rs), the doc comments, crates/orb-cli/tests/info.rs, tests/web_index.rs, docs/ui_spec.md (File > Info's Last event row) and any guide text (orb help song-json and orb help composing) that quotes orb info's output.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 orb info's text and File > Info show the loop and the last event as song positions counted from 1 (e.g. 1.1 to 89.1, 87.4)
- [x] #2 orb info --json has loop_start, loop_end and last_event as song-json positions; loop_start_bar and last_event_bar are gone; loop_bars and last_event_tick are unchanged
- [x] #3 The web index drops its last_event_bar and loop_start_bar columns without breaking any deployed web app (task-346), and docs/web.md is updated
- [x] #4 orb info --help, docs/ui_spec.md, the guides and the tests are updated; cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. SongFacts keeps the loop as ticks (loop_start, loop_end) and prints positions with rbs::json::position_name (the song-json formatter): text "Loop: on, 1.1 to 89.1 (88 bars)", "Last event: 87.4"; --json gets loop_start, loop_end, last_event and loses loop_start_bar, last_event_bar. 2. Web index: the parts keep the full 16-column rows; format_2 drops last_event_bar and loop_start_bar for index-v2.json (no version bump), format_1 still writes last_event_bar for index.json. 3. UI SongInfo.last_event is the position string. 4. Docs, help, tests.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Note from task-346 (2026-12-01): orb web-index --output-v1 derives the format-1 index.json from the format-2 rows by dropping columns by name (webindex::format_1). Format 1 has last_event_bar, so if task-348 drops last_event_bar from format 2 while index.json is still published (until task-350 removes it), format_1 must still write that column (compute it, don't take it from the v2 row). The format-1 output must stay byte-identical to f796a46's, as task-346's test checks.

Branch: worktree-agent-a9ac4fc2de616158d

Index decision (no version bump): crates/orb-ui/src/collection.rs reads song columns by name through Table::cell, which returns null for a column that is not in song_columns; the reader reads dir, file, error, mod_name, mod_variants, mode, loop_on, loop_bars and tempo_bpm and never last_event_bar or loop_start_bar (they appear only in a test fixture). So pages of format 2 already deployed read the new index-v2.json unchanged; index-v3.json is not needed. docs/web.md 8.1 now says a removed column no page reads does not raise the version.
Format 1: index.json must stay byte-identical, so it cannot be derived from the new format 2 text. The parts and the combine step keep the full old 16 columns (webindex::ROW_COLUMNS); build_both makes format 2 (format_2 drops last_event_bar and loop_start_bar by name) and format 1 (format_1 drops the four format-2 columns, keeps last_event_bar) from them. web_index.rs test format_1_beside_format_2 checks the old column list, the rows against format 2, and Calm's last_event_bar 176.
Before (release orb built Nov 21, ~/rb-songs/songs/!Acid-Brain-2.rbs): "Loop: on, start bar 0, 206 bars", "Last event: bar 207"; json loop_start_bar 0, last_event_bar 207, loop_bars 206, last_event_tick 158208.
After: "Loop: on, 1.1 to 207.1 (206 bars)", "Last event: 207.1"; json loop_start "1.1", loop_end "207.1", last_event "207.1", loop_bars 206, last_event_tick 158208.
Failed first runs: the guide test (docs lines under 100 columns) and web_index (a row map indexed by a missing key) failed once each, fixed.
Full cargo test --workspace --no-fail-fast (load average 40 on the machine, about an hour): 131 binaries, 1297 passed, 2 failed (the two above); after the fixes songjson (16) and web_index (4) pass; the rest does not touch the changed lines, so it was not rerun. clippy (native, wasm32 orb-web) and nightly fmt --check clean.

Index check on the real collections (~/rb-songs/songs, ~/rb-mods/mods, read-only; --songs-commit 6e0b92e --mods-commit bfbd8c9), the orb of 7457d24 (scratch worktree and target dir, removed afterwards) against this branch's orb, both with --output-v1: cmp of the two format-1 files is identical, sha256 57e85497fd01af82ea97b354bcd106c3d3c825a966f8981a666b730d94e7d500 (not task-346's 126bb53e: the collections have moved since). The index-v2.json files differ (22ba578d... old, 17c2f2ab... new); with last_event_bar and loop_start_bar removed from the old one (python3 -I, columns and rows) it equals the new one: True, 6492 songs.

Review round 1 (send back), fixed: (1) File > Info's Loop row now shows the loop as orb info does ("on, 2.1 to 10.1 (8 bars)", "off, ..."): SongInfo has loop_start, loop_end, loop_bars and loop_text(), unit test loop_row_from_the_facts, docs/ui_spec.md updated. (2) The commit's Testing section names what ran. (3) docs/web.md: the long line rewrapped, the build-web.sh code span on one line. (4) SongFacts::loop_start_pos, loop_end_pos and last_event document that a point not on a 32nd prints floored. Rerun: cargo test -p orb-ui -p orb-cli --no-fail-fast 52 binaries 640 passed 0 failed; clippy --all-targets and clippy -p orb-web wasm32 with -D warnings clean; nightly fmt --check clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
orb info and File > Info show the loop and the last event as song-json positions ("Loop: on, 1.1 to 207.1 (206 bars)", "Last event: 207.1"). orb info --json has loop_start, loop_end and last_event and no loop_start_bar or last_event_bar; loop_bars and last_event_tick are unchanged. index-v2.json drops last_event_bar and loop_start_bar without a version bump (the page reads columns by name, and neither of these); index.json (format 1) is byte-identical to before and keeps last_event_bar, made from the full rows by webindex::format_1. Docs (web.md, ui_spec.md, composing.md), orb info --help and the tests are updated. Tests: cargo test --workspace --no-fail-fast 1297 passed, the 2 failures were fixed and rerun green; clippy native and wasm32 and nightly fmt are clean.
<!-- SECTION:FINAL_SUMMARY:END -->
