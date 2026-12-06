---
id: TASK-381
title: Survey the original's Edit menu (pattern and song modes) against orb
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-04T17:05:00Z'
updated_date: '2026-12-04T17:23:00Z'
labels:
  - re
  - ui
  - docs
dependencies:
  - TASK-382
references:
  - docs/ui_spec.md
  - crates/orb-ui/src/app.rs
priority: medium
type: spike
ordinal: 342700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: orb's Edit menu grew piecemeal (its own Cut/Copy/Paste/Duplicate Pattern and a one-level Undo, docs/ui_spec.md section 18; the two Initialize commands of task-306; the pattern editors). What the original's Edit menu items do was read only for song mode's Initialize commands (docs/ui_spec.md, "The Edit menu in song mode [C]"). The user wants a full survey of the original's Edit menu in both pattern mode and song mode, compared with orb, to see what is missing, what matches exactly and what differs.

Scope: every item of Rebirth.exe's Edit menu (resource SMNU 128; command ids 301.. and up), in pattern mode and in song mode: its name in each mode, when it is enabled (the menu update sub_42BC83), what it does (the command handler sub_42C204 and what it calls: song messages to ReBirth.dll, the clipboard format, which device/pattern/section it acts on, focus rules), its shortcut, and any dialog. Read the disassembly (IDA copies only); the test machine's screenshots docs/test_machine/menu_edit.png and menu_edit_song.png show the menus.

Then compare with orb (standalone app, plugin, web app): orb-ui's Edit menu and its commands (crates/orb-ui, crates/orb-player, orb-engine's song messages).

Output: a new section in docs/ui_spec.md (the original's Edit menu, [C] facts with addresses) with a table: item, mode, original behavior, orb status (exact / different: how / missing / orb-only). Then ONE Decide task for @pingw33n (--type spike -l decision,ui; this task depends on it) that lists every Edit menu item, the matching ones included: for each, the mode(s), what the original does, what orb does and the status, and for each difference or missing item the options and a recommendation. Its acceptance criterion: the user decides each difference; the agreed changes become follow-up tasks. No separate follow-up task per item (the user's change of 2026-12-04). A new defect of the original goes into docs/original_bugs.md too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every item of the original's Edit menu is listed for pattern mode and song mode with its name, enable rule, shortcut and behavior, each [C] with addresses checked against the disassembly
- [x] #2 docs/ui_spec.md has the survey section and a comparison table with orb's status per item (exact / different / missing / orb-only), covering the standalone app, the plugin and the web app
- [x] #3 One Decide task for @pingw33n lists every Edit menu item (matching ones included) with the mode(s), the original's and orb's behavior and the status, and options and a recommendation for each difference or missing item; its acceptance criterion is that the user decides each difference and the agreed changes become follow-up tasks; this task depends on it and the table references it
- [x] #4 No code changes; no IDA database saved
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Open copies of Rebirth.exe.i64 (and ReBirth.dll.i64 if a song message needs it) headless, read-only.
2. Read the SMNU 128 Edit items (ids, names, shortcuts), the song window's menu update sub_42BC83 (enable rules per mode, the focused row/device), the command handler sub_42C204 and its callees (sub_42B319, sub_42B928, the Shift/Randomize/Alter/Transpose code, the clipboard globals, the song msgs 25..31 for the loop items), and whether the device windows or other windows handle the same command ids.
3. Compare with orb-ui's Edit menu (crates/orb-ui/src/menu.rs, app.rs, the plugin and web builds).
4. Write a new docs/ui_spec.md section with the [C] facts and the comparison table; update section 12's note; add any defect to docs/original_bugs.md.
5. File follow-up tasks (To Do, unassigned, no milestone) and Decide tasks (@pingw33n) for the missing/different items, referenced from the table.
6. Check the ACs, final summary, Done, one docs commit.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a52719c6f2e20e1ba (worktree .claude/worktrees/agent-a52719c6f2e20e1ba, based on 2c54b19).

Supervisor's course correction (the user's change, 2026-12-04): no follow-up task per item; ONE Decide task listing every item with options and recommendations. Description and AC 3 updated accordingly; task-382 filed, task-381 depends on it.

Evidence (IDA: headless copies of Rebirth.exe.i64 and ReBirth.dll.i64 in the scratchpad, opened force_headless, closed save=false; the menu text read from /Users/pingw33n/dev/openrb-338/original/Rebirth.exe with a Python byte search, read only):
- SMNU 128 Edit text at file offset 0x181092: 301 Cut#X .. 324 Preferences..., shortcuts X C V L T J K R Y U; names of 301..305 from string group 400128 (50..57, 62..66).
- Menu update sub_42BC83: song mode (+0x1060) 301/302 on, 303/304 by clipboard SONG (sub_42B216), 305 renamed and disabled (sub_470BE3 0x42BFA5), 306/307 on, 308/309 with record (+0x1062). Pattern mode by focused row +0x8C: 303 rows 310 311 314 315 316 318 319 321 322; drum rows 310..313 315 317 319 320; 304 never enabled. App update sub_40B977 (no song window): generic names, disabled; 324 enabled.
- Handler sub_42C204: pattern mode 301 sub_42BA21 (copy+clear), 302 sub_42B48D, 303 sub_42B319, 305 sub_42B928; song mode 301 copy+msg 25, 302 sub_42B714 (record off, msg 24, SONG marker), 303 record off+msg 26, 304 msg 27, 306/307 msgs 29/28, 308/309 msgs 31/30. 310..322 per device: 303 sub_43D14F shift, sub_448718 Transpose dialog (CTransposeDialog, OK sub_44866D), sub_43CBE0/43CCB4/43CBFB randomize, sub_43CD98/43CDB3/43CEAB alter; 808 sub_440985/4409BE/441B56/441B78/440ACE/441BEA/440BBE/441B9A; 909 sub_4444B5/4444EE/445B40/445B62/444654/445BD4/444744/445B84.
- Clipboard: in-app object at app +0x390 (sub_46BC64), types TBPT (both 303s), 80PT, 90PT, SONG; no clipboard import in the exe.
- RNG: three 16-bit LCGs (0x4DE070/74/78), w = 13709w + 13849, r(n) = w / (65536/(n+1)+1), seeded from sub_48D5C4.
- DLL: song handler table 0x10151D6C + 4*msg; msgs 24..27 all -> 0x10012371 = echo reply only (sub_1001D690): the song-mode loop clipboard does nothing in 2.01 (OB-30, [G] not observed). Msgs 30/31: sub_1001FEB0 / sub_100201E0 over sub_1001FFE0 (touched-controller table at track +4+ctrl).
- Transpose: atoi stored as a byte (0x4486B1), range check on the signed byte; sub_448718 always returns true (0x448794) so Cancel writes and marks modified (OB-31).
- Other windows: xrefs to every pattern function come only from sub_42C204; a byte search for push 12Dh/12Fh/136h and sub eax,12Dh finds only sub_42BC83, sub_42C204, sub_40B977 and two dialog layout ids (0x43B259, 0x448421). The 303/808/909 views have no handler of their own.
- orb: crates/orb-ui/src/menu.rs (Edit menu at the menu_button("Edit") block, EDIT_ITEMS, INIT_ITEMS, can_init), shortcuts.rs, pattern_editor.rs (shifted within the length, transposed by 1 wrapping over 13 rows, flags kept), drum_editor.rs (shift within the length).
- Test machine not used (nothing needed it; OB-30 could be confirmed there optionally, see task-382 item 6).

Review round 1 (send back), fixed:
1. Status rule made consistent (exact = same behavior, nothing added or left out): Clear Pattern (orb adds Undo and does not mark an already-empty pattern modified, menu.rs clear_pattern_at) and Initialize Loop/Song (orb's Undo) are now 'different' in 28.4 and task-382 items 5 and 11.
2. The web page's differences (Cut/Copy are browser clipboard events, Paste Pattern pastes only the page's own copy; section 26) and the plugin's own clipboard read added to the 28.4 intro, rows Cut/Copy/Paste and task-382 items 1..3.
3. OB-30 and OB-31 got the provenance sentence (IDA headless disassembly, not llvm-objdump).
4. OB-31's trigger corrected: any amount whose low byte is 244..255 or 0..12, among the 3-digit ones 244..268, 500..524, 756..780.
5. 28.1's legend rewritten (text#key=id?help, as Cut#X=301?101000) and wrapped.
6. The Transpose prose line in 28.3 wrapped; no added prose line is now over 100 columns (only table rows and an OB heading, as the existing ones).
7. task-382: Ctrl/Cmd+L is taken in orb (file browser path field, shortcuts.rs EDIT_PATH; the web page takes it too); the Shortcuts paragraph and item 12 now say so, with options for Copy Touched Controls' keys.
8. task-382 items 1, 2, 3, 5, 10, 11, 20, 21 give their options; 17, 18, 19 spell theirs out.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Surveyed all 24 items of the original's Edit menu (SMNU 128, ids 301..324) in pattern and song mode: names, enable rules (sub_42BC83, sub_40B977), shortcuts, behavior (sub_42C204 and every callee, the in-app clipboard and its types, the Transpose dialog, the randomize/alter algorithms and their LCG, song msgs 24..31 in ReBirth.dll), all [C] with addresses (the touched-flag bookkeeping of msgs 30/31 and the RNG seed source [G]). New: docs/ui_spec.md section 28 (28.1 items, 28.2 enable rules and clipboard, 28.3 behavior, 28.4 comparison table against orb's standalone app, web page and plugin), cross-references from sections 4, 12 and 18; docs/initial_investigation.md 5.2 gets msgs 24..27; docs/original_bugs.md OB-30 (song-mode Cut/Copy/Paste/Paste Replace Loop do nothing: the DLL only echoes msgs 24..27) and OB-31 (Transpose keeps the amount's low byte; Cancel still writes and marks modified).

Result (28.4, 22 decision items): exact: Paste Replace (pattern mode, disabled in both); different: Cut/Copy/Paste/Clear Pattern, the four dead song-mode loop items, Clear in song mode, Initialize Loop/Song (orb's Undo), Vintage, Preferences; missing: Copy Touched Controls, Shift Pattern, Shift Drum, Transpose, Randomize, Alter (Shift Pattern and Transpose also differ in orb's pattern editors); orb-only: Undo, Duplicate Pattern, the four pattern editors. One Decide task, task-382 (@pingw33n), lists all 22 items with options and recommendations; per the user's change no per-item follow-up tasks. Review round 1 fixed (notes).

Branch worktree-agent-a52719c6f2e20e1ba, one commit (docs and backlog only). Tests: none (no code); IDA copies closed with save=false.
<!-- SECTION:FINAL_SUMMARY:END -->
