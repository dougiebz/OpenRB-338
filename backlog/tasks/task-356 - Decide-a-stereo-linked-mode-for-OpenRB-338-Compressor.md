---
id: TASK-356
title: 'Decide: a stereo-linked mode for OpenRB-338 Compressor'
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-02T09:20:00Z'
updated_date: '2026-12-02T10:14:00Z'
labels:
  - decision
  - player
dependencies: []
references:
  - docs/plugin.md
priority: medium
type: spike
ordinal: 324700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-351 made OpenRB-338 Compressor a VST3 effect that compresses each side on its own (the user's design: PCF, Distortion and Compressor run one engine object per side). That matches ReBirth's compressor as a channel insert (mono), but not ReBirth's master compressor, which is stereo-linked: one detector over both sides, ((L1 + L3) + R1) + R3 of each block (0x10013883, orb-engine Compressor::process_stereo), one gain for L and R. On the DAW's master bus, the recommended stand-in for ReBirth's master compressor (docs/plugin.md 14.2), the per-side plugin gives each side its own gain reduction, so a mix whose sides differ (panned 303s) is compressed differently. Measured with task-351's REAPER test: fx_master_comp (tests/songs/fx_chain) differs from orb render by RMS 0.007 per bar (peak 0.12) while the compressor is on the master, 0.0005 once it moves to a channel (docs/plugin.md 14.3, 14.4).

Options:
A. Leave it per side (as now) and keep the difference documented.
B. Add a parameter "Stereo Link" (comp.link, 0..1, default 0 so released states are unchanged) to OpenRB-338 Compressor: on, the plugin runs one engine object with Compressor::process_stereo on L and R (the master compressor exactly); off, per side as now. The editor needs a control for it outside the ReBirth panel section (ReBirth's compressor section has no such switch), e.g. a menu item Options > Stereo Link that sets the parameter.
C. A fifth plugin, OpenRB-338 Master Compressor, always linked.

Recommendation: B, with the default off, since the plugins are not released yet the default could also be on; a host parameter keeps it automatable and saved. The REAPER generator (tests/reaper/chain.rs) would then set it on for the master's Compressor and fx_master_comp's bars 1 to 3 should drop to the noise of the other songs.

Context not in the code: the user's design note of 2026-12-01 asked for per-side processing for these three effects; the master compressor's link was found by task-351's comparison.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Decided by the user on 2026-12-02: option B. OpenRB-338 Compressor has a host parameter comp.link ("Compressor Stereo Link", 0..1, default off, automatable and saved), set by the editor's Options > Stereo Link (a checkbox with a tooltip). On, the plugin runs orb-engine's Compressor::process_stereo on both sides, ReBirth's master compressor (one detector over both sides, one gain); off, each side on its own as a channel insert.

Implemented in task-351's commit (crates/orb-plugin/src/fx.rs, fx_editor.rs, orb-ui fx_view.rs; docs/plugin.md 14.1). tests/fx.rs the_linked_compressor_is_the_master_compressor: linked, the plugin equals the engine's process_stereo sample for sample on both sides. The REAPER generator links the master's Compressor; fx_master_comp's difference from orb render dropped from RMS 0.007 per bar (bars 1-3) to 0.00002, except bar 3 at 0.0017, where the threshold changes.
<!-- SECTION:FINAL_SUMMARY:END -->
