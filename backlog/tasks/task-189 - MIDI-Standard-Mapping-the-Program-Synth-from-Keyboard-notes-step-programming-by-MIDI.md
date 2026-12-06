---
id: TASK-189
title: >-
  MIDI Standard Mapping: the Program Synth from Keyboard notes (step programming
  by MIDI)
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-11-15T12:31:00Z'
updated_date: '2026-12-04T15:11:00Z'
labels:
  - player
  - ui
  - re
milestone: m-7
dependencies:
  - TASK-182
references:
  - docs/standard_midi_mapping.md
  - crates/orb-player/src/midi.rs
  - crates/orb-ui/src/model.rs
priority: low
type: feature
ordinal: 204000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
task-182 implemented the original's MIDI Standard Mapping as a source-independent layer (crates/orb-player/src/midi.rs) but left out one part: in the keyboard mode "Program Synth from Keyboard" (mode 10, set by MIDI notes 95 and 64 or the Options menu), notes 12..63 program steps of the focused section instead of selecting patterns. docs/standard_midi_mapping.md section 7 has the mapping from the binary (sub_4402AB for the 303s: pitch keys, octave, accent, slide, note/pause, back, pitch mode, pressed on note-on and released on note-off; sub_4435D9 / sub_447680 for the 808 / 909: notes 12..27 toggle step 1..16 of the selected instrument, 28..39 select the instrument, the 909's note 40 toggles a byte that is probably the Flam button). In orb the step editor lives in orb-ui's panel model (Panel::press with the 303 key ids, set_step808/909, select_instrument), not in player commands, so the layer needs a way to express these as panel actions (for example an Action that names the panel button and whether it is pressed or released) that the standalone app (task-188) and the plugin can apply. Follow the binary, including OB-25 (notes 30 and 31 both press Back), or record a deliberate difference in docs/standard_midi_mapping.md section 10.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In Program Synth mode the layer maps notes 12..63 of the focused section as docs/standard_midi_mapping.md section 7 says, tested with byte streams
- [x] #2 A test in crates/orb-ui shows the step programmed by MIDI on the panel and in the engine's pattern
- [x] #3 docs/standard_midi_mapping.md section 7 and 10 are updated
- [x] #4 The user checks it
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Layer (crates/orb-player/src/midi.rs): a focus kept by the layer (notes 65..68, set_focus from the panel), and in Program Synth mode notes 0..63 go to the focused section as panel actions: Action::Synth {synth, button, pressed} (303: keys 0..12, Down, Up, Accent, Slide, Note/Pause, Back for 30 and 31 (OB-25), Pitch Mode; pressed on the note-on, released on the note-off), Action::DrumStep {device, step} (808/909 notes 12..27, toggle of the selected instrument), Action::Instrument (28..39; the 909's 34 and 36 at their intended 6 and 8), Action::Flam (909 note 40). None has a player command. Byte-stream tests.
2. orb-ui: Panel::midi_button (press once, held until the release, shown pressed like a computer key) and Panel::toggle_drum_step (the original's toggle: 808 on/off, 909 value (c == 0), no hi-hat exclusion: sub_447153 directly). App::midi_map applies them and gives the layer the panel's focus.
3. Plugin: check core.rs; the plugin drops view actions (docs/plugin.md section 8) and has no panel on the audio side; record what that means, and a Decide task if applying them needs a design choice.
4. Help > Standard MIDI Mapping: the Program Synth tables (303, 808, 909) generated from the layer; the note-off sentence fixed; tests against docs section 7.
5. Docs: standard_midi_mapping.md sections 7, 9, 10 (the buttons identified by the layout sub_43FB06, the press/release of CTriggerBitmapButton, the 909's toggle value and no hi-hat clear), midi.md 6.2, ui_spec where needed.
6. examples/midi_source.rs: a "synth" mode playing the Program Synth sequence. A test in crates/orb-ui: the step on the panel and in the engine's pattern.
7. cargo test, clippy (native and wasm32 orb-web), nightly fmt; build the app (cargo build --release -p orb-ui; scripts/macos-dev-app.sh).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a39f7016fd9b49d12 (based on local main a6d7629).

IDA (read-only headless copy of Rebirth.exe.i64, closed with save=false), 2026-12-04:
- Dispatch 0x42EB90..0x42EC44: mode byte == 10 (setz 0x42EB96) and note < 64 (cmp 40h, jge 0x42EBB9): focus byte +0x8C (0x42EBC4), cases 1..4 call sub_4402AB(+0x14B8), sub_4402AB(+0x2600), sub_4435D9(+0x3748), sub_447680(+0x55F8) with (note, on) for note-on AND note-off. Notes 0..11 fall to each handler's default (nothing).
- 303 sub_4402AB: switch note-12, 21 cases (12..32); each calls vtable +0x60 of a button with "on". Keys 12..24 the pointers +0x18C..+0x1BC; 25 +0x1C0, 26 +0x1F0, 27 +0x250, 28 +0x220, 29 +0x2E0, 30 and 31 +0x2B0 (0x44050C, 0x440527), 32 +0x310.
- The buttons named by the layout sub_43FB06 (view-relative x, y; classic.tsv = view + (90, 50)): +0x1C0 (224,89) = tb303.down (314,139); +0x1F0 (249,89) = up (339); +0x250 (274,89) = accent (364); +0x220 (dword_4D9DB8 - (sub_48CD4A() & 0x2FFF) - 7665 + 3*25, intended 299; 0x44008E..0x4400A4) = slide (389); +0x2E0 (294,58) = note_pause (384,108); +0x2B0 (328,62) = back (418,112); +0x280 (325,90) = step (415,140; no note reaches it); +0x310 (20,74) = pitch_button (110,124); +0x340 (18,96) = clear. So the manual's names in section 7 are confirmed [C].
- Those are CTriggerBitmapButton (ctor sub_425118, vtable 0x4BBC74); slot +0x60 = sub_425227: on -> if enabled and not already pressed, sub_424FBC(1) and +44 = 1 (pressed); off -> if pressed, sub_424FBC(0), +44 = 0. So a second note-on on a held button does nothing (notes 30 and 31 share Back: 30 on, 31 on = one Back), and the release of either releases it.
- The 303 view's poll sub_43ED76 acts on the button's change only when its value is nonzero (the press), and the keys go through sub_43F590(i, v), which also acts only on v != 0 (0x43F5AE). So the release only shows the button up.
- 808 sub_4435D9: notes 12..27 (on only): v = (sub_4430B7(inst, step) == 0), sub_44305C(inst, step, v) (msg 62) and redraw; 28..39 (on only): sub_4433C4(0..11).
- 909 sub_447680: notes 12..27 (on only): v = (sub_4471A0(inst, step) == 0) (neg/sbb/inc 0x4476D5..0x4476D9), sub_447153(inst, step, v): stores v and sends msg 79 (sub_445CDB). So the value is 1 or 0 for every instrument (AC too: 1, not the mouse's 2; a 2 or 3 becomes 0) and the other hi-hat is NOT cleared (the mouse handler does that by its own extra sub_447153 call). 28..39: sub_4474D6(0..11), 34 -> ((u8)dword_4D991C | dword_4D995C & 0xFF00) - dword_4D9D9C (0x447C3C..0x447C60), 36 -> (dword_4D8C4C - 731) / 3 - 13 (0x447C90..0x447CAC); the globals are 0 in the file (run-time computed), intended 6 and 8 [G]. 40 (on only): byte +0x6BC (1724) = !byte (0x447D1D), the Flam button (docs/ui_spec.md section 7: +1724 the view's flam toggle) [C]; no redraw call there.

Implementation:
- crates/orb-player/src/midi.rs: SynthButton (of_note: 12..24 keys, 25 Down, 26 Up, 27 Accent, 28 Slide, 29 Note/Pause, 30 and 31 Back, 32 Pitch Mode; name() = the panel id), Action::Synth {synth, button, pressed}, Action::DrumStep {device, step}, Action::Flam; none has a command. The layer keeps the focus (notes 65..68 set it; set_focus from the caller). In KeyMode::Synth a note-on 0..63 goes to program(): 303 rows a press, 808/909 rows 12..27 DrumStep, 28..39 Instrument (909 34 and 36 at 6 and 8, the intended values), 909 40 Flam. A note-off (or velocity-0 note-on) on the channel releases the 303 button in Synth mode with a 303 focused. Tests: program_synth_303_buttons_press_and_release, program_synth_drum_steps_instruments_and_flam, program_synth_follows_the_focus_and_the_mode; no_note_sounds_a_device and keyboard_mode_notes_gate_pattern_selection updated (the note-offs in Synth mode are now 2 x 21 releases, nothing else).
- crates/orb-ui: Panel::midi_held, Panel::midi_button (press once, held until the release; sub_425227's semantics), Panel::toggle_drum_step (808 flip; 909 v = (c == 0), no hi-hat clear). App::midi_map gives the layer panel.focus each frame and applies Synth / DrumStep / Flam; App::key_held and the controls' pressed look include the MIDI-held buttons. Edits are panel events, so Link::sync sends them and note_edits marks the song modified.
- Help > Standard MIDI Mapping: synth_note_text / synth_rows generate a 303 table (8 rows) and an 808/909 table (14 rows) from the layer; the intro now says a note-off releases a held 303 button; the switches table is notes 64..127. tests/midi_help.rs the_program_synth_notes_are_the_docs holds them to the doc's new tables 7.1 and 7.2.
- Plugin: crates/orb-plugin/src/core.rs sends only the actions with a command, so the new actions are dropped with bank/focus/instrument/keyboard mode (docs/plugin.md section 8, now naming them). The plugin's Standard Mapping is off by default and has no editor setting (only the state's remote_enabled), and its audio side has no panel (the 303 edit step, the selected instruments are the panel's), so step programming there would need forwarding to the open editor: Decide task-377 (options A keep dropping, B forward to the editor, C a step editor on the audio side; recommendation A now, B with an editor setting). No plugin code changed.
- Deliberate differences recorded in docs/standard_midi_mapping.md section 10: the Flam note redraws at once (the original flips +0x6BC with no redraw call); the plugin drops the notes.
- crates/orb-player/examples/midi_source.rs: `synth` mode (Program Synth, focus 303-1, Pitch Mode on, keys C D# G high C, Accent, Pitch Mode off, focus 808, BD, steps 1 5 9 13), each note held 300 ms.

AC evidence: AC1 crates/orb-player/src/midi.rs tests program_synth_303_buttons_press_and_release, program_synth_drum_steps_instruments_and_flam, program_synth_follows_the_focus_and_the_mode (byte streams, every note 0..63 on and off per section). AC2 crates/orb-ui/tests/midi_input.rs program_synth_notes_program_steps_on_the_panel_and_in_the_engine (303 key and accent, Back by 30/31, 808 BD step on/off, 909 AC value 1 and no hi-hat clear, Flam; panel state and the engine's pattern bytes, checked against the link mirror). AC3 docs/standard_midi_mapping.md sections 7 (7.1, 7.2), 9, 10 updated; tests/midi_help.rs the_program_synth_notes_are_the_docs holds the help page to the doc tables. Totals: cargo test --workspace 1423 passed 0 failed 9 ignored; clippy -D warnings native and wasm32 orb-web clean; cargo +nightly fmt --all --check clean. App: target/OpenRB-338.app (cargo build --release -p orb-ui; scripts/macos-dev-app.sh). AC4 (the user's check) left open.

Review round 1 (the user's finding, 2026-12-04): with `midi_source synth` on the app of ac9b680 the pattern was silent.
- Cause: (a), the example's sequence. The mapping and the panel follow the binary. sub_43F590 (the pitch keys) stores only byte 0 (the pitch) of the edit step (0x43F5BB) and sends field 0 (0x43F5D4), then in pitch mode moves on (sub_43F543(1), 0x43F5EA). The note/rest byte (field 5) is toggled only by the Note/Pause button (v16[5] in sub_43ED76). orb's press_303 "keyN" does the same: it sets note, and rest is untouched; the computer keyboard's keys press the same panel buttons (keys.rs Press(key{n})), so they behave the same. A cleared 303 step is a rest (CLEAR_303_STEP rest = 1), so pitch keys alone left steps 1..4 rests. The 808 part was right: the new test hears it (the 808 channel's meter > 0 during Play) with the BD steps in the engine's pattern. The panel model is the same for every skin (the skins only draw it), so the classic panel behaves the same.
- Fix: orb_player::midi::PROGRAM_SYNTH_DEMO (shared by the example and the test): Program Synth, focus 303-1, Pitch Mode on (edit step 1), then for each step Note/Pause (the step becomes a note; Accent on step 1) and the key (C, D#, G, high C; pitch mode moves on), Pitch Mode off, focus 808, BD, steps 1, 5, 9, 13. Note/Pause is a toggle, so the run needs the 303-1's pattern cleared first (its Clear button); a new song's template has notes there (step 3 of 303-lead.json).
- Test: crates/orb-ui/tests/midi_input.rs the_program_synth_demo_programs_notes_that_play: the sequence played note by note through the app, the 303-1's engine pattern has steps 1..4 notes (rest byte 0) with pitches 0, 3, 7, 12 and step 1 accented, steps 5..16 rests, the 808's BD on 1, 5, 9, 13; Play: the mixer1 and mixer3 meters rise above 0. (h.app.new_now() in this harness panics in Link::fill_views with an empty mirror, a harness limitation outside the task; the test uses the harness's empty song plus Clear.)
- Docs: standard_midi_mapping.md 7.1 "A pitch key sets only the pitch"; the help page's Program Synth paragraph says so too.

The user's check (2026-12-04): the build of a19e92c with midi_source synth "looks good": the 303-1 plays C, D#, G, high C and the 808 BD on the quarter notes after Play. The user confirmed that a second run toggling the steps back off is expected (the original's toggles). Added: midi_source synth prints at its start "Start from a cleared 303-1 pattern: Note/Pause, Accent and the drum steps are toggles, so a second run turns them back off."

Review round 2 (the reviewer's first pass on 23bb553, send back):
1. crates/orb-ui/src/midi_help.rs: the Program Synth paragraph's 132-column line split with `\` continuations; every added .rs line checked at most 100 columns (git diff main, awk on length).
2. Stuck 303 button: the layer now remembers each held note's button (StandardMapping.held: note, synth, button); its note-off releases that button whatever the focus or mode (note_off no longer reads mode/focus). A mode change by note 64/95/96 releases the held buttons first (set_mode). StandardMapping::release_held(time, out) lets go of all. In the app (midi_window.rs) App::midi_release_held clears the layer's and the panel's held buttons; midi_frame checks each frame (before and after the messages) a Held context (channel, keyboard mode, doc_serial, device choice, open inputs) recorded when a button is held, and lets go on any change; midi_choose lets go at once; stale layer entries without a held panel button are forgotten. Deliberate difference in docs/standard_midi_mapping.md section 10 (the original routes the note-off by the current focus and mode, so its sub_425227 pressed flag can stick). Tests: orb-player a_held_button_is_released_by_its_note_off_after_a_focus_change (and the mode-change releases in program_synth_follows_the_focus_and_the_mode, keyboard_mode_notes_gate_pattern_selection); orb-ui midi_input midi_held_buttons_are_released_after_focus_mode_and_channel_changes (focus change then note-off, re-press not swallowed, Options menu mode change, MIDI mode note, channel change).
3. Nits: controller.rs control() takes midi_held out of the panel for the call and puts it back (no clone); docs/plugin.md section 8 paragraph rewrapped.

Review round 3 (send back on 276b68d): (1) a note-on of a note already held (no note-off in between) that now maps to another (synth, button) first releases the button it held (midi.rs program()); the same button keeps today's behavior. Test a_retriggered_note_lets_go_of_the_button_it_held (303-1 Accent held, focus to the 303-2, note again: 303-1 Accent released, 303-2 Accent pressed; the note-off releases the 303-2's). (2) midi_window.rs: the Held context is built once per hold; each frame midi_held_same compares it without allocating (MidiIn::open_iter, new, no list). (3) The comment at midi_release_held's dropped releases. (4) docs/standard_midi_mapping.md section 10: the retrigger, and notes 30 and 31 held together release Back on either note-off, as in the original.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The Standard Mapping's Program Synth notes (step programming by MIDI) are mapped, from the binary (Rebirth.exe sub_42EAAF 0x42EB90..0x42EC44, sub_4402AB, sub_4435D9, sub_447680, the layout sub_43FB06, CTriggerBitmapButton sub_425227, the 303 poll sub_43ED76 / sub_43F590).

- What the binary showed: in mode 10 a note below 64 goes, on and off, to the focused section. 303: 12..24 pitch keys, 25 Down, 26 Up, 27 Accent, 28 Slide (names now [C] from the layout positions = classic.tsv), 29 Note/Pause, 30 and 31 Back (OB-25), 32 Pitch Mode; pressed on the note-on, released on the note-off, a held button not pressed again, only the press acts. 808/909: 12..27 toggle step 1..16 of the selected instrument with v = (c == 0) (909: value 1 also on AC, no hi-hat clear), 28..39 select instruments (909 34/36 copy-protected, intended 6 and 8), 909 40 flips the Flam button (+0x6BC). Note-offs do nothing on the drums.
- orb: the layer (crates/orb-player/src/midi.rs) keeps the focus and gives Action::Synth / DrumStep / Instrument / Flam; the standalone app applies them to the panel (Panel::midi_button, Panel::toggle_drum_step; held 303 buttons shown pressed), the edits reach the engine as mouse edits and mark the song modified. Help > Standard MIDI Mapping shows two new generated tables (303; 808/909). The plugin drops these view actions as it drops bank/focus/instrument/mode (its Standard Mapping is off by default, has no editor setting, and its audio side has no panel): Decide task-377 created.
- Docs: standard_midi_mapping.md sections 7 (rewritten as 7.1/7.2 with addresses), 9 (items 4, 5), 10; midi.md 3 and 6.2; original_bugs.md OB-25; plugin.md section 8 (one sentence); ui_spec.md (the help page row).
- examples/midi_source.rs gains a `synth` mode for the user's check, playing orb_player::midi::PROGRAM_SYNTH_DEMO. Review round 1 (the user: silent pattern): the first sequence set pitches only; a pitch key sets only the pitch (sub_43F590, 0x43F5BB) and a cleared step is a rest, so each step now gets its Note/Pause before its key; the test the_program_synth_demo_programs_notes_that_play holds the programmed pattern (notes, not rests) and hears the 303-1 and the 808.
- Tests: cargo test --workspace 1427 passed, 0 failed, 9 ignored; clippy native and wasm32 (orb-web) clean; nightly fmt clean. No engine change (no corpus run needed; the engine code is untouched).
- Branch worktree-agent-a39f7016fd9b49d12, one commit on main.
- The user checked it on 2026-12-04 (build of a19e92c): "looks good"; a second run toggling the steps back is expected. midi_source synth now prints a reminder to start from a cleared 303-1 pattern.
- Review round 2: a held 303 button is released by its own note's note-off whatever the focus or mode, and all are let go on a mode, channel, input or song change (docs/standard_midi_mapping.md section 10, a deliberate difference); the help page's long line split; no per-control clone.
- Review round 3: a note held again without its note-off, for another button, releases the button it held first; the held-context check does not allocate per frame.
<!-- SECTION:FINAL_SUMMARY:END -->
