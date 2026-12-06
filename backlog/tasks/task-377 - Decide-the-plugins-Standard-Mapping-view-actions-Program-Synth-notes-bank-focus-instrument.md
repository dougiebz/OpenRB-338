---
id: TASK-377
title: >-
  Decide: the plugin's Standard Mapping view actions (Program Synth notes, bank,
  focus, instrument)
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-04T13:36:00Z'
updated_date: '2026-12-04T15:19:00Z'
labels:
  - decision
  - player
  - ui
milestone: m-7
dependencies: []
references:
  - docs/plugin.md
  - docs/standard_midi_mapping.md
  - crates/orb-plugin/src/core.rs
priority: low
type: spike
ordinal: 340700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by task-189 (the Program Synth notes of the Standard Mapping).

**Context.** The VST3 plugin runs the Standard Mapping on its audio side (crates/orb-plugin/src/core.rs, Engine::message) and sends only the actions that have a player command; its view actions are dropped (docs/plugin.md section 8: bank, focus, instrument, keyboard mode). task-189 added the Program Synth notes (docs/standard_midi_mapping.md section 7) as view actions too (Action::Synth, Action::DrumStep, Action::Instrument, Action::Flam): the original's step programming edits through the panel's own state (the 303's edit step and pitch mode, the drum machines' selected instrument), which the plugin's audio side does not have; the plugin's panel (orb-ui's App) exists only while the editor is open. So in the plugin these notes do nothing. The plugin's Standard Mapping is off by default and the editor has no setting for it (only the saved state's remote_enabled turns it on), so no user reaches this today.

**Options.**
- A. Keep dropping the view actions in the plugin (today's behavior; docs/plugin.md section 8 says so).
- B. Forward the view actions from the audio side to the open editor through a lock-free queue (rtrb, as the standalone's MIDI input), and apply them there with the standalone's code (App::midi_map's view branch, crates/orb-ui/src/midi_window.rs); with the editor closed they are discarded. The edits then go back through the plugin's PluginPort as a mouse edit does. The editor's focus would also be given to the layer.
- C. Model the step editor's state on the audio side (the 303 edit step, pitch mode, the selected instruments) so the notes work with the editor closed: a second copy of the panel's step editor.

**Recommendation.** A while the plugin has no Remote MIDI setting; B together with the task that adds the setting to the editor (if one is wanted), since step programming is a view function in the original too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The user chooses A, B or C, recorded in the final summary with the date
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The user decided on 2026-12-04: no changes to the plugin (option A). The plugin keeps dropping the Program Synth step-programming actions; its Standard Mapping stays off with no editor setting.
<!-- SECTION:FINAL_SUMMARY:END -->
