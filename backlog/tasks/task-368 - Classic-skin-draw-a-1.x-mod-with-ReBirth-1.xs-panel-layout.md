---
id: TASK-368
title: 'Classic skin: draw a 1.x mod with ReBirth 1.x''s panel layout'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-03T12:02:00Z'
updated_date: '2026-12-04T10:18:00Z'
labels:
  - ui
  - re
  - rbm
dependencies: []
references:
  - docs/rbm.md
priority: low
type: feature
ordinal: 335700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-03) wants a 1.x mod drawn in the classic skin as ReBirth 1.x drew it. A 1.x mod is detected by the prefix "(1.x)" in its name. Its panel bitmaps were made for 1.x's layout, which differs from 2.0's. Not scheduled: the user asked to file this without a milestone. Blocked by task-367 (the user provides the IDA database of ReBirth 1.5's executable).

Reference: the user's screenshot of ReBirth 1.x is kept outside git at ida/ref/rebirth-1x-panel.png, in the local, untracked ida/ folder. Differences from 2.0 visible in it, to be confirmed in the 1.5 disassembly:
- There is no 909: only 303-1, 303-2 and the 808, and the mixer has three channels.
- There is no compressor: no COMP section in the effects column, no COMP switches on the channels and no master COMP.
- The distortion has only AMOUNT (no SHAPE).
- There is no shuffle: no SHUFFLE knob in the transport and no shuffle buttons in the pattern sections.
- The 808 section picks its instrument with a rotary selector (AC..CH). There is no mod or kit display box.
- The effects column is ordered MASTER, PCF, DELAY, DIST.
- The transport has MIDI and Sync LEDs, Tempo, the Pattern/Song mode switch, Bar, and Loop Start/Length. The logo reads ReBirth RB-338 with four round lights.
- Other elements sit in different places, and the overall size differs.

What to do:
- Recover 1.x's panel layout (element positions, the bitmap regions taken from a mod, and which controls exist) from the 1.5 executable's database. Record it in docs/ with addresses, [C]/[G], as for 2.0's classic panel (milestone m-8, the classic skin).
- Draw a "(1.x)" mod in the classic skin with that layout. Controls that 1.x lacks are not drawn.
- Decide (Decide: task for the user if not obvious) how the missing features behave while such a mod is shown: the 909 and the compressor still play from the song or are hidden only, and how the user gets at them.
- The modern skin and 2.0 mods are unchanged.
- The user checks it with their 1.x mods.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 1.x's panel layout is recovered from the 1.5 executable and documented with addresses
- [x] #2 A mod named with the (1.x) prefix is drawn in the classic skin with 1.x's layout, without the 909, the compressor and the other controls 1.x lacks
- [x] #3 The behavior of the missing features while a 1.x mod is shown is decided and implemented
- [x] #4 2.0 mods and the modern skin are unchanged
- [x] #5 The user checks it with their 1.x mods
- [x] #6 cargo test --workspace, clippy and nightly fmt pass
- [x] #7 "(1.x) Standard ReBirth.rbm" is built by an orb command from the 1.5 exe (byte-for-byte reproducible), recrypted, written to ~/rb-mods/mods/ and listed in tests/refs/thirdparty_mods.json
- [x] #8 The 1.x mods are reconverted from their sources by a committed, reproducible tool (images at 1.5's sizes, no scaling; samples, names, descriptions, web and Demo.rbs kept), written to ~/rb-mods/mods and listed in tests/refs/thirdparty_mods.json
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. RE the 1.5 exe (copy of ReBirth_1.5.exe.i64, read-only): the main view's section placement, each section's constructor (bitmap ids, frame counts) and layout method (view rects), the hit areas of the 808; the exe's resources (RT_BITMAP 12015..12563, AIFF 1000..1024, about bitmaps 13000..13002). Compare with the user's 1.x mods (sizes, JPEG form) and the screenshot.
2. docs: docs/ui_spec.md new section (the 1.x panel with addresses, [C]/[G]); docs/rbm.md new section (the 1.5 exe's resources, the user's 1.x mods' form, the (1.x) Standard ReBirth mod and its command, SHA-256).
3. orb-ui: assets/ui/classic_1x.tsv (624 x 395, no 909, comp, shuffle, dist shape, mixer 4); ClassicSkin picks it for a kit whose INFO name starts with (1.x); the bitmaps whose 1.x size differs from 2.0's (12061, 12062, 12064, 12559..12563) are resized back to the 1.x size when a mod has them at the 2.0 size; compose takes the panel size; the backdrop's shadows follow the skin's aspect. The modern skin and the 2.0 table unchanged.
4. Missing features: implement the recommendation (the 909, compressor, shuffle, dist shape keep playing from the song, only not drawn; their keys and the modern skin reach them) and file a Decide: task for the user.
5. orb-cli: orb mod pack-standard-1x --rebirth-exe ReBirth.exe (1.5): RT_BITMAP reader in the PE module, RLE8 BMP decoder, the 2.0-size stretch (Lanczos3) and JPEG q92 4:4:4 as the user's 1.x mods, splash from 13000; no samples (all 25 equal 2.01's). Reproducible; write ~/rb-mods/mods/(1.x) Standard ReBirth.rbm, add it to tests/refs/thirdparty_mods.json as an original:false entry.
6. Tests: the 1.x table and skin choice, the resize, 2.0 unchanged (existing classic tests), the decoder and builder on synthetic input; cargo test --workspace, clippy, nightly fmt. Build the app, screenshots of 1.x mods and the 2.0 classic skin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Added on 2026-12-04, when the user started the task:
- The ReBirth 1.5 database is ~/rebirth_1.5/ReBirth_1.5.exe.i64, with ReBirth_1.5.exe next to it, outside the repository. Open a copy read-only and never save it. No test may need the 1.5 exe: the CD image (ORB_CD_ISO) has only 2.01.
- Deliver "(1.x) Standard ReBirth.rbm": ReBirth 1.5's own standard look as a 1.x mod. It holds the 1.5 exe's panel graphics and those of its drum samples that differ from Standard.rbm (assets/Standard.rbm, the 2.01 kit), in the form the user's 1.x mods have.
  - Build it with an orb command from the 1.5 exe, like `orb mod pack-standard`, reproducible byte for byte.
  - Recrypt it as orb loads mods, and write it to ~/rb-mods/mods/. That is the only file the task writes there: never change, delete or commit anything else in ~/rb-mods.
  - Add it to tests/refs/thirdparty_mods.json, as the mods without an original are (task-311).
- The user reviews the result in the app.

Branch: worktree-agent-aa77ca260486a6a0c (based on next, f47943d).

RE of ReBirth_1.5.exe (copy of the .i64 in the scratchpad, closed save=false). The exe has RTTI class names (REBIRTH, TRANSPORT_VIEW, PATTERN_VIEW, TB303_VIEW, TR808N_VIEW, MIXER_INPUT_VIEW, MASTER_VIEW, PCF_VIEW, DELAY_VIEW, DIST_VIEW, P_SLIDER, LED_NUMBER_VIEW). A view's place is set by its parent's layout method through sub_425540(x, y, w, h) on the child at this+offset; the constructors give the bitmap ids and frame counts.
- REBIRTH layout sub_40A0B0: wood (0,0,16,395) and (608,0,16,395); transport (16,0,592,50); master (526,50,82,83), PCF (526,133,82,104), delay (526,237,82,93), dist (526,330,82,65); pattern sections (16, 50/165/280, 70,115); focus bars (86, .., 4,115); 303s (90,50/165,366,115), 808 (90,280); mixer channels (456, 50/165/280, 70,115). Panel 624 x 395. No 909, no compressor, three rows.
- TRANSPORT_VIEW ctor sub_409080, layout sub_409880: LEDs 12041 (3,10) and (3,31), tempo (44,27,27,16) arrows (73,26)/(73,35), mode 12016 (161,2,26,19), loop 12551 (315,2,18,22), play..record (96+32i,21,33,25), bar (271,27), loop start (329,27), loop length (372,27). No shuffle knob. Same places as 2.0 apart from the LEDs (2.0: (55,2), (90,2) in the panel).
- PATTERN_VIEW ctor sub_407BF0, layout sub_407F60: grid 12554 (1,19,68,40), banks 12555 (1,58,68,30), steps display (36,94,19,16), up (56,93), down (56,102), on 12556 (x obfuscated, 4,13,14). No shuffle button.
- TB303_VIEW layout sub_402890: every rect equals 2.0's (relative to the section).
- TR808N_VIEW ctor sub_41BAA0, layout sub_41C610: equals 2.0's; selector 12525 (306,41,29,30) 12 frames span 40; steps sub_41CA40/sub_41C930 at (16,91) cells 16; mouse sub_41CE60: strip hit sub_41CC00 y from 91 to the view's bottom (24 high, 2.0: 17), legend and upper labels sub_41CC50/sub_41C950 as 2.0's.
- MIXER_INPUT_VIEW ctor sub_407250, layout sub_407610: mute 12550 (3,4), dist 12040 (42,25,24,11), pcf 12040 (42,44), pan 12552 (10,25), delay send (42,78), fader 12032/12031 (10,59,w obfuscated,54), meter 12558 (51,4,14,15). No comp switch.
- MASTER_VIEW ctor sub_4080E0, layout sub_408350: meters 12557 (16,24,15,56), (50,24); fader (33,25,15,54). No comp switch.
- PCF_VIEW ctor sub_4126A0: faders P_SLIDER sub_412210 (4+19i, 51, 16, 43) (2.0: 15 x 45), LED_NUMBER_VIEW (10,21) (layout sub_429180: digits at (0,1), arrows at (9n+1, 0/9)), mode P_SWITCH sub_412310 (49,21,9,h), on ON_BUTTON sub_412410 (3,2,16,16), meter sub_412500 (64,2,13,16).
- DELAY_VIEW ctor sub_408480, layout sub_4088C0: on (3,3), steps (9,23), up (29,22), down (29,31), triplet 12017 (49,22,9,18), pan (12,58), feedback (53,58), meter (64,3): 2.0's offsets, the section 22 px higher.
- DIST_VIEW ctor sub_408C60, layout sub_408ED0: amount 12552 (31,27), on (3,3), meter (x obfuscated, 3). One knob.
- Obfuscated coordinates: a few layout arguments are computed from runtime globals (anti-tamper; 0x407FC2 dword_46C50C, 0x4076CC.., 0x41C610 dword_46BD24, 0x408F19 dword_49E588, 0x402890 dword_46C2F4, 0x412310 dword_49DC30), zero in the file; taken as 2.0's values and checked on the screenshot.
- Resources of the 1.5 exe (SHA-256 of ReBirth_1.5.exe above): RT_BITMAP (type 2), not JPEG: 12015..12563 (51 ids; 12553 836 x 58 has no reference in the code), 8-bit RLE8 with their own palettes; 13000..13002 471 x 340 4-bit (about screens), 135..139 24-bit. AIFF 1000..1024: all 25 equal ReBirth 2.01's byte for byte (808 and Startup). Sizes differing from 2.0: 12061 82x83 (98), 12062 16x395 (510), 12064 82x104 (111), 12559..12563 67x25 (65).
- The user's 59 (1.x) mods: 50 JPEGs each (12015..12563 without 12553) + splash.jpg 256x185 + 24 808 AIFFs + Startup.aif; JPEG baseline 4:4:4 at IJG quality 92 (DQT matched); the 8 bitmaps above are at the 2.0 sizes in all 59, stretched from the 1.x size (Lanczos matches best: mean |diff| 3.3 for 12061 against 4.4 bilinear, 6.7 nearest, on AabArpRb which carries the 1.5 standard look); the splash of a mod without one is resource 13000 at 256x185 (Lanczos, 1.63).

Decision filed: task-370 (Decide: the 909, compressor and shuffle while a 1.x mod is shown), assigned to @pingw33n. Implemented its recommendation A for review: the missing features keep playing from the song, they are only not drawn and take no clicks; their keys, the pattern editors, View > Modern and any 2.0 mod reach them. task-368 depends on it.

Added scope from the user (2026-12-04, via the supervisor): the 60 (1.x) mods in ~/rb-mods/mods were converted for the 2.0 UI (some images scaled). Reconvert every 1.x mod from its source in ~/rebirth-archive-ia/songs_x_mods/ReBirth 1.5 mods (rebirth.cz) + sources.zip with a committed, reproducible tool: panel images at 1.5's sizes, no scaling; the 808 samples and the startup sound as in the source; the same names, descriptions, web field and Demo.rbs as the current files. Write them recrypted into ~/rb-mods/mods (replacing the (1.x) files), update tests/refs/thirdparty_mods.json as task-311 does, check whether the songs manifest depends on 1.x samples, re-run the image-size survey. Also from the supervisor: find out in the 1.5 exe how 1.x draws an image whose size differs from the standard one.

How 1.x draws a bitmap of another size (the supervisor's question), read in the 1.5 exe: never scaled. No StretchBlt import; the one StretchDIBits (0x430722, sub_430370) loads a bitmap 1:1 into a memory DC; every draw is BitBlt (sub_430A30, 0x430A6B). Pictures (sub_4295C0 -> sub_429D00) are drawn whole at their own size; PICT_BUTTON_VIEW3 (sub_4285E0, draw sub_4286D0 -> sub_429BA0) takes its 2-frame cell from the bitmap's width; PICT_SEQ_CONTROL / PEAK_METER_VIEW (sub_426E10 / sub_428770, draw sub_426F90) cut frame k at k*(w+1) across or k*(h+16) down (sub_429C00, 0x429C1A) with the constructor's w x h; switches (sub_427900), displays (sub_41B590), 808 LEDs (sub_41CA40) and the grid (sub_4289A0 -> sub_429C50) likewise use fixed cells; VSLIDER reads track and handle sizes from the bitmaps (sub_427D70). Implemented: bitmaps::Op::fixed, fixed=1 on those rows of classic_1x.tsv; the earlier to_1x resize (stretched-back 2.0 sizes) is removed since the mods are now native. docs/ui_spec.md 27.5.
Reconversion: orb mod pack-1x (crates/orb-cli/src/mod1x.rs, with 24/32-bit DIB support: 16 exes have 24-bit bitmaps) and tools/rb1x_mods.py (pairs by the 'Original: X.exe' line of each mod's description). Run of 2026-12-04 over a scratch copy of the archive: 59 of 59 converted, from the zip and from the unpacked folder the same 60 SHA-256s. Unpaired sources: rb33L (2).zip (RB-33L (2).exe, another release) and rb33-industrial (cracked).zip (its exe is byte for byte that of rb33i industrial (3o3ind).zip, SHA-256 87b0a5da...6662). No mod without a source. Every mod's samples, Demo.rbs and INFO equal the earlier conversion's byte for byte (verify script), so tests/refs/thirdparty_songs.json is unaffected. Image-size survey after: 41 mods at 1.5's sizes exactly; 19 keep their own bitmaps of other sizes (listed in docs/rbm.md 17.3), which 1.x drew as they are. Written to ~/rb-mods/mods: the 59 (1.x) files replaced and (1.x) Standard ReBirth.rbm (now unscaled, 318,982 bytes, SHA-256 6556a6f2...0cf3); manifest entries rewritten (slots kept, files and sha256 new); ORB_THIRDPARTY_MODS_DIR tests: mods 395 load and equal the manifest, every_thirdparty_mod_composes 395.
The archive's '_conversion into v2.0 mod notes.txt' (not the user's): confirmed 12553 unused (no reference in the 1.5 exe) and the AIFF 1000..1024 names (1.5's AIFFs equal 2.01's DLL resources of the same ids byte for byte); wrong: the splash size 256 x 200 (the earlier conversion's are 256 x 185); not checked, not used: 135..139 unused, the 27-item resize list, the 909/comp copies. Nothing from it is in docs/ unconfirmed.

Acceptance evidence (2026-12-04):
- AC1: docs/ui_spec.md section 27 (27.1 layout with the 1.5 exe's addresses, 27.5 how a bitmap of another size is drawn), docs/rbm.md section 17.
- AC2: assets/ui/classic_1x.tsv (624 x 395, 291 rows); ClassicSkin::of_kit picks it for an INFO name starting (1.x); tests/classic_1x.rs (7 tests); the composed panel of (1.x) AabArpRb overlays the user's screenshot (no element out of place).
- AC3 not checked: the user decides in task-370; option A (hidden only) is implemented for review.
- AC4: classic.tsv unchanged; the existing classic tests (pixel-for-pixel against the viewer reference) pass; the modern skin's code untouched apart from the backdrop's height, which is 510 for every 624 x 510 skin.
- AC6: cargo test --workspace 1391 passed 0 failed; cargo clippy --all-targets -D warnings clean; cargo +nightly fmt --all --check clean; python tool tests OK.
- AC7: orb mod pack-standard-1x, 318,982 bytes, SHA-256 6556a6f2...0cf3, same on every run; in ~/rb-mods/mods and the manifest.
- AC8: orb mod pack-1x + tools/rb1x_mods.py; 59 of 59 converted, reproducible from the zip and the folder; samples, INFO and Demo.rbs equal the earlier files byte for byte; ORB_THIRDPARTY_MODS_DIR mods test 395 load and equal the manifest; every_thirdparty_mod_composes 395.

Review round (2026-12-04), the crossfade with the 1.x panel: View > Modern to Classic with a 1.x mod faded only the classic panel's 624x395 rectangle over the opaque modern panel, so the modern panel above and below it never faded and vanished at the fade's end. The same held the other way. A mod change in Classic between a 1.x and a 2.0 mod swapped the panel and the desk at once.
Fix (crates/orb-ui/src/app.rs):
- When the two panels differ in size, each view is drawn whole by paint_whole: its backdrop (desk, shadows) and its panel, in a child Ui with multiply_opacity. The modern view is opaque and the classic one goes over it at the fade's alpha, so the window crossfades end to end.
- A mod change in Classic between panels of two sizes starts a kit fade (kit_fade: the old ClassicSkin, Fade 0 to 1): the old mod's view is opaque and the new mod's view goes over it at the alpha. A theme fade drops a running kit fade.
- Panels of one size are unchanged: the 2.0 theme fade is still the modern panel plus paint_over, and a change between two 2.0 mods is still immediate.
Test: classic_1x.rs a_1x_fade_fades_the_whole_window counts the partly transparent meshes that span the window and are over half its height (the new view's desk at the alpha) in each frame where 0.05 < alpha < 0.95. It checks Modern to Classic and back, 2.0 to 1.x and back in Classic (via App::kit_fading, App::fade_whole_views), a 2.0 theme fade staying the overlay, and a 2.0 to 2.0 mod change having no fade. docs/ui_spec.md 27.4 is updated.

Review round result: cargo test --workspace 1392 passed, 0 failed (one more than before, the new test). Clippy -D warnings clean, nightly fmt --check clean. target/OpenRB-338.app rebuilt; web rebuilt with scripts/build-web.sh --index scratchpad/index-368.json (exit 0).

2026-12-04: the user reviewed the 1.x panel with the crossfade fix (3086c6f) in the web build and the app: "looks good" (AC5). The user accepted task-370's recommendation, option A, which this task implements (AC3); task-370 is Done and the dependency on it is removed. Rebased onto next (79d7eeb, task-369).

Review round 1 (2026-12-04, send back), fixed:
1. app.rs: resize_id's doc comment had ended up above paint_whole; each function has its own doc again.
2. docs/ui_spec.md 27.1: the obfuscated arguments (4, 15, 36, 299, 64, 18) are 2.0's values, not read from 1.5; now tagged [G] (checked by the screenshot overlay), not [C].
3. The commit's Testing count is the count of the run after this amend (below).
4. apply_theme: a mod change during a running kit fade started the new fade at 0 from the fade's target, a small pop. kit_fade now keeps the old kit (type KitFade = (Kit, Arc<ClassicSkin>, Fade)), and the new fade starts from what is on screen. Back to the old mod: the current view goes under and the old one over it from 1 - a, the same picture. To a third mod: the fade starts from the more visible view (a >= 0.5 the current one, else the old one). The test a_1x_fade_fades_the_whole_window now reverses at a >= 0.3: the next frame's alpha is 1 - a within 0.05, and it then rises monotonically to the end. The old code gave 0 there.
5. The subject names engine too, for the PE resource reader (crates/orb-engine/src/samples/pe.rs, id_type_resources).

Review round 1 result: cargo test --workspace 1393 passed, 0 failed (the same count as before this round, because the fade test was extended, not added; the 1392 of the earlier round was before the rebase onto next brought task-369's test). Clippy -D warnings and nightly fmt --check are clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A mod whose INFO name starts with (1.x) is drawn in the classic skin with ReBirth 1.x's panel (624 x 395: three rows, no 909, compressor, shuffle or SHAPE), read from the user's IDA database of ReBirth 1.5's exe (REBIRTH layout sub_40A0B0 and each section's constructor and layout method; docs/ui_spec.md 27). 1.x draws every bitmap 1:1 (BitBlt only; sequence views cut frames at the control's fixed cell, 27.5), implemented as Op::fixed. Panels of two sizes crossfade as whole views, desk included (View > Modern/Classic with a 1.x mod, and a 1.x/2.0 mod change in Classic; review round). The missing features keep playing and keep their keys but are not drawn and take no clicks: option A of task-370, decided by the user on 2026-12-04. New orb mod pack-standard-1x builds (1.x) Standard ReBirth from the 1.5 exe, and orb mod pack-1x with tools/rb1x_mods.py reconverted all 59 user 1.x mods from their original .exe files at the exe's sizes, unscaled, keeping their samples, INFO and Demo.rbs byte for byte (so the songs manifest is unaffected); the 60 files were written to ~/rb-mods/mods (the user commits them) and tests/refs/thirdparty_mods.json updated. The user checked it in the web build and the app on 2026-12-04: looks good. Tests: cargo test --workspace all pass; clippy and nightly fmt clean; the gated third-party mods and compose tests pass on the user's folder. Branch worktree-agent-aa77ca260486a6a0c, one commit on next (79d7eeb).
<!-- SECTION:FINAL_SUMMARY:END -->
