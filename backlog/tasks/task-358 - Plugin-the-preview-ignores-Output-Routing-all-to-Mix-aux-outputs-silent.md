---
id: TASK-358
title: 'Plugin: the preview ignores Output Routing (all to Mix, aux outputs silent)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-02T12:52:00Z'
updated_date: '2026-12-02T13:59:00Z'
labels:
  - player
  - ui
  - docs
milestone: m-7
dependencies: []
references:
  - crates/orb-plugin/src/core.rs
  - crates/orb-plugin/src/routing.rs
  - docs/plugin.md
priority: medium
type: enhancement
ordinal: 326700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why (the user, 2026-12-02): the plugin's preview (the panel's Play, docs/plugin.md 4.2, task-217) is the standalone app's pattern mode inside the plugin, a place to edit patterns. Today it follows Options > Output Routing (docs/plugin.md 13.1, task-300). A device taken out of Mix-L/R is then silent on the main output, and only its aux output carries it. Whether the preview is heard depends on the host:
- REAPER processes receives while stopped;
- an Ableton audio track fed from an aux output passes sound only with Monitor: In (the default Auto is silent unless armed);
- muted, missing or unwired aux tracks lose those devices.

So with routing set up (for example the ReBirth chain of task-351, docs/plugin.md 14.2), the preview can be partly or entirely silent.

What to do (the user's decision, 2026-12-02): the preview ignores Output Routing.
1. During the preview every device is in Mix-L/R and every drum instrument is in its machine's bus, as if every box of the Output Routing window were checked. The routing itself (the document, Shared's bits, the window, the state) is not changed.
2. During the preview every aux output (buses 1..26) is silent. Otherwise a setup that wires the aux outputs hears each routed device twice: dry in Mix, and through the DAW tracks.
3. Entry and exit are clean. A channel out of Mix freezes its level and pan smoothing (the original's quirk Q-6, docs/original_bugs.md; 0x100136B7 skipped). On entering the preview, such a channel must not glide from the stale frozen gains: decide and document how its gains start (for example snapped to the current targets), and make it deterministic. On leaving the preview, the routing applies again as it does today when a box is unchecked. A drum instrument returning to its bus, and leaving it again, follows the existing semantics of 13.1.
4. Outside the preview nothing changes: normal playback and the corpus or export renders are bit-identical to now.

Where: crates/orb-plugin/src/core.rs (the preview's entry and exit, and where the routing goes to the player each block, core.rs:637), crates/orb-plugin/src/routing.rs, and the engine's routing (Frame::block_taps, drums::render_split) only if needed. Docs: docs/plugin.md 4.2 and 13.1, and docs/plugin_usage.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 During the preview every device and drum instrument plays in Mix-L/R as with the full routing checked, and every aux output is silent; tests in crates/orb-plugin cover a routing with devices and drums unchecked
- [x] #2 Entering and leaving the preview with channels out of Mix gives no glide from stale gains; the behavior is documented and tested
- [x] #3 Outside the preview the output is bit-identical to before (existing routing and corpus tests pass unchanged)
- [x] #4 docs/plugin.md 4.2 and 13.1 and docs/plugin_usage.md describe it
- [x] #5 The user checks the preview in REAPER and Ableton with routed devices
- [x] #6 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. core.rs Engine::next_block: after modes(), the routing given to the player is OutputRouting::default() (every box checked) while self.preview, else the Shared bits as now. The document, Shared's bits and the state are not touched.
2. Entry: in the same place, while previewing, each mixer channel that the current song's last block rendered out of Mix-L/R (current().frame.routing.to_mix[c] false) gets its gains snapped to its targets before the block: a new engine method Frame::snap_gains(c) (gain_l = target_l, gain_r = target_r; f32 copies, no arithmetic). Deterministic: it happens at the first preview block, and the targets are those of the last mixer update (every 16 blocks, run for every channel whatever the routing). It is what a channel that stayed in the Mix holds once its smoothing settled. A level or pan change of the preview set then glides from there as for any channel in the Mix.
3. Exit: nothing special. The routing applies again from the first non-preview block: a channel out of the Mix freezes its gains where the preview left them (Q-6 as today), a drum instrument leaves its bus at once (13.1).
4. Aux silent: BlockOut.taps is the zero block for a block rendered in the preview, so all 26 buses are 0 at 44.1 kHz and through the resampler, with the Mix's latency.
5. Outside the preview no code path changes: the routing and taps are as before; corpus_golden, export_equal and tests/outputs.rs unchanged.
6. Tests in crates/orb-plugin/tests/outputs.rs: (a) preview from the start with devices and drums unchecked: Mix bit-identical to the default routing's preview, every bus exactly 0; (b) entry after the 303-1 sat out of the Mix while its level changed: gains equal the targets at entry, the preview Mix within 1 LSB of the default routing's run (the old code glides from the stale gain); (c) exit: buses sound again, the routed channel's gains freeze, the Mix excludes it. Engine unit test for Frame::snap_gains.
7. Docs: plugin.md 4.2 and 13.1, plugin_usage.md (Preview mode and Output Routing), original_bugs.md Q-6 orb line.
8. fmt, clippy, cargo test --workspace; rebase; bundle for the user's check.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a42e873c997852b84

Research: the routing reaches the player once per block in core.rs Engine::next_block (Audio::set_routing, then render_call copies it into current.frame.routing, orb-player lib.rs:880). Frame::block_taps skips the smoothing (0x100136B7) and the mix loop (0x10013742) for a channel with !to_mix[c], so gain_l/gain_r (+0xB0/+0xAC) freeze; mixer_update (every 16 blocks) still sets target_l/target_r (+0xA8/+0xA4) for every channel whatever the routing (frame/mod.rs mixer_update). The taps are a copy before the gains; the drum split is bit-identical to the bus when every box is checked (13.1).

Implementation:
- core.rs: Engine::route() after modes(): outside the preview the Shared bits as before; in the preview OutputRouting::default(), and before that each channel with current().frame.routing.to_mix[c] false (the routing the current song's last block rendered with; a fresh song's is the default) gets Frame::snap_gains(c). next_block hands out the zero tap block for a preview block, so every aux bus is 0 (also through the resampler, which interpolates the block taps).
- orb-engine frame/mod.rs: Frame::snap_gains(c), gain = target as f32 copies (no arithmetic, no rounding point). Not called by any render path of the export.
- Entry choice: snapped to the targets of the last mixer update. Why: a channel that stayed in the Mix holds them (to its f32 fixed point) once smoothing settled; the frozen gains can be arbitrarily stale (an old level, or 1e-6 for a song loaded while out of the Mix). Deterministic (the first preview block). The preview set's own level/pan change is a target change at the next mixer update and glides as for any channel. Exit: nothing special, the routing applies from the first non-preview block (Q-6 freeze where the preview left the gains; drum outputs leave the bus at once).

Evidence:
- Without the snap (snap_gains call commented out) a_device_out_of_the_mix_enters_the_preview_at_its_level fails: at the entry block the 303-1 has gain_l 0.29646 (frozen at level 100) against target 0.024658 (level 40): a 12x glide from the stale gain. With it the gains equal the targets within 1e-6 and the preview's Mix is within 1 LSB of the run that kept the 303-1 in the Mix.
- the_preview_plays_everything_in_the_mix_and_silences_the_buses: full_mix with 303-1 and 808 out of the Mix and 808 BD, 909 SD, 909 CP out of their bus, preview from the activation: Mix bit-identical to the default routing's, all 26 buses exactly 0, at 44.1 and 48 kHz (buffers of 333); after Stop the buses sound again and the routed Mix differs.
- The existing tests/outputs.rs routing tests pass unchanged.

AC evidence: AC1 outputs.rs the_preview_plays_everything_in_the_mix_and_silences_the_buses (routing with 303-1, 808 out of Mix and 808 BD, 909 SD, 909 CP out of bus: Mix bit-identical to full routing, 26 buses 0, 44.1/48 kHz). AC2 a_device_out_of_the_mix_enters_the_preview_at_its_level (gains = targets at entry, Mix within 1 LSB of a never-routed run; fails without the snap: gain 0.296 vs target 0.0247; exit freezes the gains) and frame::tests::routing::snapped_gains_are_the_targets; documented in plugin.md 13.1 'The preview'. AC3 cargo test --workspace 1354 passed 0 failed, incl. corpus_golden, export_equal and the existing outputs.rs routing tests unchanged. AC4 plugin.md 4.2 and 13.1, plugin_usage.md section 1 and 6, original_bugs.md Q-6. AC6 cargo test --workspace, cargo clippy --all-targets -D warnings (macOS) and cargo xwin clippy -p orb-plugin -p orb-engine --target x86_64-pc-windows-msvc, cargo +nightly fmt --all --check: all clean. main had not moved past 4d38cc9: no rebase needed.

AC 5: the user checked the dev-3871a2f build on 2026-12-02 (installed in ~/Library/Audio/Plug-Ins/VST3; the REAPER and Ableton steps of the report: routed devices and drums, aux outputs on tracks, the panel's Play and Stop) and said "good", relayed by the supervisor.

Review round 1 (send back): removed the stale "AC5 is the user's check (left open)" from the AC evidence note; criterion 5 is checked (the user's check, 2026-12-02).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The plugin's preview (the panel's Play) now ignores Options > Output Routing, as the user decided on 2026-12-02. Branch worktree-agent-a42e873c997852b84, one commit on main 4d38cc9.

- During the preview every block renders with every box checked (core.rs Engine::route gives the player OutputRouting::default()), and the preview's blocks hand out zero taps: all 26 aux outputs are exactly 0, at 44.1 kHz and resampled, with the Mix's latency. The routing itself (document, Shared, window, state) is unchanged, so released states and parameter ids are unaffected.
- Entry: a channel the current song's last block left out of the Mix has its L and R gains snapped to their targets (new orb-engine Frame::snap_gains: f32 copies, no arithmetic) before the first preview block. It enters at its current level and pan, where a channel that stayed in the Mix would have settled, instead of gliding from gains frozen by Q-6 (possibly long stale, or the 1e-6 of a song loaded while it was out). This is deterministic. A level or pan change of the preview set then glides as for any channel.
- Exit: the routing applies again from the first block after the preview, as when a box is unchecked. A routed channel freezes its gains where the preview left them, and a drum instrument leaves its bus at once.
- Outside the preview no code path changed.

Numbers: with the 303-1 and the 808 out of the Mix and three drum instruments out of their bus, the preview's Mix is bit-identical to the default routing's and every bus is 0 (44.1 and 48 kHz). The 303-1, out of the Mix while its level went 100 -> 40, enters within 1 LSB of a run that kept it in. Without the snap its gain at the entry was 0.296 against a target of 0.0247.

Tests: cargo test --workspace 1354 passed, 0 failed (corpus_golden, export_equal and the existing tests/outputs.rs routing tests unchanged and passing). New tests: outputs.rs the_preview_plays_everything_in_the_mix_and_silences_the_buses and a_device_out_of_the_mix_enters_the_preview_at_its_level, and frame::tests::routing::snapped_gains_are_the_targets. Clippy -D warnings passes on macOS and on Windows (cargo xwin clippy, x86_64-pc-windows-msvc), and nightly fmt is clean.

Docs: plugin.md 4.2 and 13.1 ("The preview"), plugin_usage.md (Preview mode, Output Routing), original_bugs.md Q-6 (orb line).

User check (AC 5): the user checked the dev-3871a2f build in REAPER and Ableton on 2026-12-02 (installed in ~/Library/Audio/Plug-Ins/VST3, following the REAPER/Ableton steps of the report) and said "good", relayed by the supervisor.
<!-- SECTION:FINAL_SUMMARY:END -->
