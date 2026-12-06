---
id: TASK-379
title: '303 pattern editor: a randomizer panel (Random/Alter, amounts, a live overlay)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-04T15:40:00Z'
updated_date: '2026-12-04T17:47:00Z'
labels:
  - ui
dependencies:
  - TASK-380
references:
  - crates/orb-ui/src/pattern_editor.rs
  - docs/ui_spec.md
priority: medium
type: feature
ordinal: 341700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-04) wants a 303 pattern randomizer in the 303 pattern editor, based on the closed pull request 9 by lovkov-ops (github.com/pingw33n/OpenRB-338/pull/9, head a632d692; its crates/orb-ui/src/random.rs, scale.rs, generate.rs). The PR is not merged: only its randomizer ideas and scale table are reused, redesigned by the user as below. Credit: the commit carries `Co-authored-by: lovkov-ops <355405461+lovkov-ops@users.noreply.github.com>`. The PR's other changes (logo, rename, .rbsx format, build scripts) are not taken. Read its files with `gh api repos/pingw33n/OpenRB-338/contents/crates/orb-ui/src/<file>?ref=a632d692bc34c05b2ac15e3f42d450102f3b3560` as data.

The user's design (2026-12-04):

Opening
- A button with a dice icon next to Shuffle in each 303 pattern editor window (303-1, 303-2; the 808/909 editors are unchanged). Clicking it latches it down and expands the editor window to the right, uncovering the randomizer panel; clicking again (or closing the panel) collapses it.
- The panel, top to bottom: a Scale dropdown; Random and Alter as radio-like buttons (one selected); "Amount" with three values Note, Accent, Slide (0..100%); a Reroll button; an Apply button.

Rows that change (on the editor's piano roll)
- The note rows of the piano roll are highlighted for the notes the randomizer may use (the note pool). Toggling a row's highlight with the mouse works like the step grid: dragging from an unhighlighted row spreads highlighting, from a highlighted row spreads unhighlighting.
- Scale dropdown: "None" (no note rows), "Chromatic (All Notes)", then a short list rooted on C (no Key selector; the 303's octave is C..high C): Major, Minor, Harmonic minor, Dorian, Phrygian, Major pentatonic, Minor pentatonic, Blues, Whole-tone, Diminished, Bass (root, 5th, flat 7th). Choosing one sets the highlighted rows. A manual highlight shows the dropdown empty, unless it equals one of the scales, which it then shows.
- The Up, Down, Accent and Slide rows become pressable: highlighted like the note rows; a highlighted row is one the randomizer changes.

Amounts (stable randomness)
- Each roll gives every step fixed random numbers in 0..1 (and Alter one shuffle order). Moving a slider only adds or removes values at the edge, never reshuffles. Reroll makes a new roll with the same settings.
- Note (Random): a step is a note when its number is below amount x 0.75 (100% = the natural random line, about 3 steps in 4; lower thins it in a fixed order, like decay; 0% = all rests). Its pitch is drawn from the highlighted note rows. Up/Down follow the Note amount on the note steps (both highlighted: split between them, never both on one step).
- Accent and Slide (Random): on when the step's number is below the amount (0% none, 50% a fair coin, 100% every step).
- Alter: moves existing values instead of making new ones. A row's amount is the share of steps that take part in the shuffle (0% no change, 100% every taking-part step's value moves elsewhere). All rows share the per-step numbers and the one shuffle order, so rows with equal amounts select the same steps and the same shuffle and move together; different amounts drift apart. NOTE moves the note with its rest flag.
- Everything works within the pattern's length (steps beyond it untouched).

Overlay
- The randomized pattern is a live overlay, heard at once: a function of the base pattern + the settings + the roll, recomputed when anything changes.
- It plays only while both the editor window and its randomizer panel are open. Switching the editor's pattern restores the old pattern and puts the overlay on the new one. Manual edits while the panel is open edit the base, and the overlay recomputes on top.
- Apply persists the overlay into the pattern as one undo step and marks the song modified; the preview alone does not mark it modified. Closing the panel reverts (keeps the panel's settings). Closing the editor window with the panel open removes the overlay and closes the panel, so a reopened editor matches what plays.
- Saving a song, export and renders use the base, never an un-applied overlay.
- The panel's settings (scale or highlighted rows, Random/Alter, amounts) are kept per 303 window in the app's settings file, not in the song.

Standalone app, plugin editor and web app alike (the pattern editors exist in all three).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A dice button next to Shuffle in each 303 editor latches and expands the window to the right with the panel (Scale, Random/Alter, Note/Accent/Slide amounts, Reroll, Apply); clicking again collapses it
- [x] #2 Note rows and the Up/Down/Accent/Slide rows are highlighted and toggled (with drag) as specified; the Scale list (None, Chromatic (All Notes), the C-rooted scales) sets them, and a manual highlight shows the dropdown empty unless it matches a scale
- [x] #3 Random and Alter follow the amount rules with stable randomness (sliders never reshuffle; Reroll does); equal Alter amounts move rows together; only within the pattern's length; tests cover the rules
- [x] #4 The overlay plays only with the editor and the panel open, follows a pattern switch, recomputes on manual edits, reverts on closing the panel or the editor, Apply is one undo step; save, export and renders use the base; tests cover it
- [x] #5 The panel's settings persist per 303 window in the settings file; docs/ui_spec.md describes the panel
- [x] #6 The commit credits lovkov-ops (pull request 9) with a Co-authored-by line
- [x] #7 The user checks it
- [x] #8 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. crates/orb-ui/src/randomizer.rs (new): the pure part. The C-rooted scale list (None, Chromatic (All Notes), Major, Minor, Harmonic minor, Dorian, Phrygian, Major/Minor pentatonic, Blues, Whole-tone, Diminished, Bass) as 13-bit note-row masks (high C with C); the panel's settings (mode, note rows, Up/Down/Accent/Slide rows, Note/Accent/Slide amounts) as one Copy value; a roll = a seed whose xorshift64* stream gives every step fixed numbers in 0..1 (note, pitch, up/down, direction, accent, slide; for Alter one shared number and one shuffle key); overlay(base, settings, roll) for Random and Alter within the length. Unit tests for every rule (thinning in a fixed order, no reshuffle on slider moves, reroll, equal Alter amounts move together, length).
2. The overlay mechanism: the link's mirror and the song stay the base. A new Port::send_unsaved (default: send) carries the overlay to the engine as a whole-pattern command; the plugin's port sends it to the engine without its state mirror (OrbParams::edit), so the host's state, the clip export and a reload keep the base. Link gets a process-wide pattern revision bumped on every mirror write and song (re)load; the editor keeps what it sent (pattern, revision, bytes) and resends when the base changed under it, restores the base (send_unsaved of the mirror's bytes) when the panel or editor closes or the pattern switches, and drops its record on a new song. doc.modified changes only on Apply.
3. pattern_editor.rs: the dice button after Shuffle (painted in code, latched), the panel to the right (Scale combo, Random/Alter, Note/Accent/Slide sliders, Reroll, Apply), row highlights on the piano keys and flag labels with click and drag toggling (grid_press), the overlay shown in the grid (base notes outlined), Apply = one write_pattern (one Undo) and the overlay rests on that pattern until the next change of the settings or roll. A song change (doc_serial) closes the panel.
4. settings.rs: per-window tables randomizer_303_1 / randomizer_303_2 (mode, notes, rows, amounts), read leniently, merged as the other keys.
5. Tests: orb-ui tests/pattern_editor.rs (panel opens/collapses, highlights and drag, scale list, overlay plays only with editor+panel, follows a pattern switch, recomputes on edits, reverts on closing, Apply one Undo and modified, save uses the base, song change, settings persist); orb-plugin test that the plugin's state keeps the base.
6. docs/ui_spec.md section 23 subsection for the randomizer; Decide task(s) for choices the task does not make, recommendation implemented.
7. Screenshots via orb-plugin editor_preview; build the app; workspace tests, clippy native and wasm32, nightly fmt; one commit with the Co-authored-by line.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-ae667d3f393a34dbc (based on local main 504c820).

Research (2026-12-04):
- Pull request 9 (head a632d692) read as data with gh api: random.rs (xorshift64* Rng, randomize at 1/4 flag and 3/4 note chance, alter along one Sattolo chain), scale.rs (KORG's 37 scales with keys and BAZE 2 harmony). Reused: the RNG, the 3/4 and 1/4 natural lines, the idea of moving fields along one cycle, the C-rooted subset of the scales. Not reused: keys, the GENERATE menu, MOVE, the panel glow.
- Where the song lives: Link::patterns (the mirror) is what Save (document::compose via song_bytes) and Export (export_to_inner -> song_bytes) write. The plugin keeps a second copy, Main::doc.patterns, filled by OrbParams::edit (instance.rs mirror()) from every pattern Command; it is the host state, the clip export (editor.rs clip_file) and the source of a rebuilt engine (reload/activate). So sending the overlay through the normal Command::Pattern path would have put it into the plugin's state: a separate path was needed.

The overlay mechanism (as built):
- Port::send_unsaved(Command) (default = send): native Player and the web's WebPort send it as any command; PluginPort sends it with OrbParams::edit_unsaved, which goes to the engine without touching doc.patterns.
- Link::send_unsaved_pattern(row, p, bytes): builds msg 41 sub 44's Command::Pattern; refuses (false, retried next frame) while the backlog holds commands or the pattern is a deferred unplayed Undo's, so the engine never takes an older copy after it.
- Link::pattern_rev: a process-wide counter value bumped on every mirror write (write_mirror, Step303, Clear303, drum steps, header Shuffle/Steps), on queue_song/show_song/reset_view, and when Link::sync sees a new player generation.
- Editor keeps Rand::sent = (pattern, pattern_rev, bytes). App::randomizer_sync(k) runs every frame after the windows: overlay = randomizer::overlay(mirror base, settings, roll) when the window and panel are open and no Apply rests on the pattern; sends it when the bytes changed or pattern_rev moved; sends the mirror's base back to a pattern whose overlay no longer plays (panel or window closed, pattern switched, Apply). The mirror is never written by the overlay, doc.modified changes only on Apply (write_pattern), Apply = editor_edit = one Undo.
- A new song (doc_serial changed since the panel opened) closes the panel.

Layout numbers (headless tests at 624 x 532): the 303 window closed 494.8 wide with the dice (fits the 512 of MIN_WINDOW_W's rule), open 603.8 wide (panel 96 + line 5 + spacing). First try with a 150-point panel and egui's separator: 669.6 x 522 (the separator took the screen's height) and it pushed the window off the panel's right edge, the close button out of reach in a 624 window: panel narrowed to 96, separator replaced by a painted line as high as the editor. egui's resizable(false) window kept its largest width after the panel collapsed: editor_frame::show_window now uses Window::auto_sized() (all four editors; drum_editor and min_window tests unchanged, 19 and 3 pass).

Failed hypotheses / fixes during the work:
- Tests first clicked stale hit rects: egui moves a window that grows past the screen's right edge on the next frame; the tests' dice() helper runs 3 frames after the click.
- The Scale popup list cut off its last items (Bass) at egui's default height: height(400).

Decision filed: task-380 (song change closes the panel; the overlay rests after Apply; Up/Down rate 0.25 of the Note amount; Alter's note row; defaults; the expanded window does not fit the 536-point minimum main window), recommendations implemented.

Screenshot (plugin editor preview, the panel open, C# added to Minor so the dropdown is empty, overlay with base outlines): cargo run --release -p orb-plugin --example editor_preview -- --click 38,11 --click 112,195 --click 555.8,87 --click 92,341.5 --screenshot randomizer_plugin.png

AC evidence: 1 the_dice_opens_the_randomizer_panel_at_the_right_and_closes_it; 2 rows_highlight_by_click_and_drag_and_the_scale_shows_a_matching_highlight + randomizer unit test the_scale_list_is_rooted_on_c...; 3 randomizer unit tests (thinning, no reshuffle, equal Alter amounts, length) + sliders_never_reshuffle_reroll_does_and_alter_moves_the_values; 4 the_overlay_plays_only_with_the_editor_and_its_panel_open, the_overlay_follows_a_pattern_switch_and_manual_edits_of_the_base, apply_is_one_undo_and_saving_uses_the_base, a_new_song_closes_the_panel_and_leaks_no_overlay, plugin the_randomizers_overlay_stays_out_of_the_plugins_state_until_apply; 5 the_panels_settings_are_kept_per_window_in_the_settings_file + docs/ui_spec.md 23.1; 6 the commit's Co-authored-by line; 8 workspace tests 1445 pass, clippy native and wasm32 (orb-web, orb-worklet) clean, nightly fmt clean.

Review round (2026-12-04, the user's two changes via the supervisor):
1. Alter's note row filtered by the highlighted note rows (task-380 point 4 decided): taking_part() takes a predicate; the Note row admits a step when it is a rest or its pitch row is highlighted (note_or_rest()); notes on other rows keep their step; Up/Down unfiltered. New unit test alter_moves_only_rests_and_notes_on_highlighted_rows (C and C# highlighted, 40 seeds). Doc comment of alter() and docs/ui_spec.md 23.1 updated; decision recorded in task-380's notes.
2. A 'Randomizer' header at the panel's top: egui's Heading text style (the window title's font), INK (brighter than the INK_DIM section labels), a 1-point SLATE_LINE line under it like the editor's dividers. Panel width unchanged (96); the 624-point fit test passes.
Note: editor_preview reads the user's own settings file (Settings::load), so the screenshot runs' key click toggled C# in the user's randomizer_303_1 table; a second identical run toggled it back (notes 0..12 again, as the user had it).

AC 7: the user checked the rebuilt app (target/OpenRB-338.app, build 2026.1204.1715) on 2026-12-04 and said "looks good" (relayed by the supervisor).

Review round 2 (2026-12-04, verdict send back). Rebased onto local main 4cb2253 (task-381's docs; no conflict).
1. Plugin GUI close with the panel open left the overlay in the engine: the instance now records each pattern it sent unsaved (Main::unsaved) and OrbParams::restore_unsaved sends the document's pattern again; called from EditorApp::editor_closed, the failed-frame path in ui (self.app = None), and the next editor opening (for what a full queue refused). New test closing_the_plugins_gui_with_the_panel_open_restores_the_base (engine == overlay, then restore, engine == base), reading the engine through a new #[doc(hidden)] Core::audio_mut.
2. Act::Dice and the window close no longer clear the applied mark: an Apply rests through closing and reopening.
3. The applied mark ends on a change of the window's pattern (Editor::rand_pattern_seen in editor_follow, editor_select and randomizer_sync), so switching away and back plays the overlay again. Tests for 2 and 3 added to apply_is_one_undo_and_saving_uses_the_base.
4. Unhighlighted Up/Down cleared by Random and Alter: kept; task-380 point 7 added (options, the 303's cancel rule, recommendation); docs 23.1 states the exception.
5. send_unsaved_pattern no longer sets Link::mark (a pattern carries no value the panel follows), so a slider drag does not hold the panel's following back; noted in 23.1 (the web's unapplied count still includes the command).
6. The overlay waits while a deferred Undo write holds the pattern: noted in 23.1.
8. No screenshot run this round.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The 303 pattern editors have the randomizer panel of the user's design (docs/ui_spec.md section 23.1), in the standalone app, the plugin's editor and the web page.

- crates/orb-ui/src/randomizer.rs (new): the C-rooted Scale list (None, Chromatic (All Notes), 11 scales), the per-window settings, rolls (fixed per-step numbers from a seed, xorshift64* as pull request 9's), the overlay for Random and Alter within the length (Alter's note row filtered by the highlighted note rows, the user's decision of task-380 point 4); 10 unit tests.
- crates/orb-ui/src/pattern_editor.rs: the dice button after Shuffle (painted in code, latched), the panel at the right under a 'Randomizer' header (96 points; the open window is about 604 points and fits the panel's native 624), row highlights with click and drag on the piano keys and flag labels, the overlay shown with the base outlined, Apply as one Undo (Randomize Pattern / Alter Pattern), App::randomizer_sync.
- The overlay mechanism: Port::send_unsaved and Link::send_unsaved_pattern send the overlay to the engine as a whole pattern without touching the mirror (the song); the plugin's port bypasses its state copy (OrbParams::edit_unsaved). Link::pattern_rev tells the editor when the engine may hold another copy. Save, Export, the plugin state and clip export keep the base; modified changes only on Apply. A new song closes the panel.
- crates/orb-ui/src/settings.rs: tables randomizer_303_1 / randomizer_303_2 (absent at the defaults).
- editor_frame: the editor windows are auto_sized, so they shrink when the panel collapses.
- Decision task-380 filed (six points; point 4 decided 2026-12-04, the others open, recommendations implemented).

Tests: cargo test --workspace 1447 pass in 142 binaries (new: 10 randomizer unit tests, 8 randomizer tests in orb-ui tests/pattern_editor.rs, orb-plugin tests/editor.rs the_randomizers_overlay_stays_out_of_the_plugins_state_until_apply and closing_the_plugins_gui_with_the_panel_open_restores_the_base; the plugin restores the song's patterns when its GUI closes); cargo clippy --all-targets -D warnings clean; wasm32 clippy of orb-web and orb-worklet clean; nightly fmt clean. No engine change, so no corpus run.

Branch worktree-agent-ae667d3f393a34dbc, one commit on local main 4cb2253. The user checked the rebuilt app on 2026-12-04 ("looks good"): criterion 7 checked.
<!-- SECTION:FINAL_SUMMARY:END -->
