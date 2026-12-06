---
id: TASK-369
title: 'UI: faders show the same mouse cursor as knobs'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-12-04T08:39:00Z'
updated_date: '2026-12-04T09:05:00Z'
labels:
  - ui
dependencies: []
references:
  - crates/orb-ui/src/controller.rs
priority: medium
type: enhancement
ordinal: 336700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-04) wants the mouse cursor over a fader to be the same as over a knob. A knob shows the vertical-resize cursor (egui CursorIcon::ResizeVertical) while hovered or held (crates/orb-ui/src/controller.rs, fn knob, about line 170). A fader (fn fader, about line 199) sets no cursor, so it shows the default arrow.

What: fn fader sets the same cursor as fn knob, under the same condition (hovered or pointer down on it), so every fader in every place that draws the panel's controls shows it: the modern and classic skins, the mixer's channel faders, the master fader, the PCF sliders, the standalone app, the plugin editors (instrument and the effect plugins) and the web app. Nothing else changes: no change to fader behavior, hit areas or other controls' cursors.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Hovering or dragging any fader shows the vertical-resize cursor, as a knob does, in both skins, the standalone app, the plugin editors (instrument and effects) and the web app
- [x] #2 Fader behavior, hit areas and every other control's cursor are unchanged
- [x] #3 The user checks it
- [x] #4 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. fn fader in controller.rs sets ResizeVertical on hover or press, as fn knob. 2. All faders (skins, mixer, master, PCF, plugin editors, web) go through this one function; check other fader code by grep. 3. Test in tests/interaction.rs via PlatformOutput.cursor_icon. 4. test, clippy, fmt, app and bundle builds.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-acdb27f0718c16ca4 (based on next d992dac).

fn fader (controller.rs) now sets CursorIcon::ResizeVertical when hovered or pointer down, as fn knob. grep: every fader of the panel (both skins, mixer, master, PCF, standalone, plugin editors, effect plugins' fx_view via control_input, web) is drawn and handled by this one function; no other fader code exists, so no other change was needed. Test: interaction.rs fader_shows_the_knobs_vertical_resize_cursor reads PlatformOutput.cursor_icon (hover, press, away). cargo test --workspace all ok, clippy and nightly fmt clean. Built target/OpenRB-338.app and target/bundled/OpenRB-338.vst3 for the user's check.

2026-12-04: the user checked the fader cursor in the app and the installed plugin build: "fader cursor good".
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
fn fader in crates/orb-ui/src/controller.rs sets the vertical-resize cursor on hover or press, like fn knob; test added in crates/orb-ui/tests/interaction.rs. cargo test --workspace, clippy and nightly fmt pass. The user checked it on 2026-12-04 in the app and the installed plugin build: "fader cursor good" (AC 3).
<!-- SECTION:FINAL_SUMMARY:END -->
