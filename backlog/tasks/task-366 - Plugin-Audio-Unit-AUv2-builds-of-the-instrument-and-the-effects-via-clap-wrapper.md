---
id: TASK-366
title: >-
  Plugin: Audio Unit (AUv2) builds of the instrument and the effects via
  clap-wrapper
status: To Do
assignee:
  - '@agent-complex'
created_date: '2026-12-03T09:37:00Z'
updated_date: '2026-12-04T10:00:00Z'
labels:
  - player
  - ui
  - docs
dependencies: []
references:
  - crates/orb-plugin/src/lib.rs
  - docs/plugin.md
  - docs/building.md
priority: low
type: feature
ordinal: 333700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-03) wants OpenRB-338 as Audio Units (AUv2) for Logic and GarageBand, the instrument and the four effect plugins (task-351), from the existing plugin code. Not scheduled: the user asked to file this without putting it in a milestone.

Approach (the cheapest, from the 2026-12-03 discussion):
- Build a CLAP of the plugins with stock nice-plug, as a build step only. CLAP stays unshipped (dropped by task-278).
- Wrap that CLAP into AUv2 with clap-wrapper (github.com/free-audio/clap-wrapper, MIT, CMake).
- No nice-plug fork: stock nice-plug's CLAP export reports continuous FloatParams as 0..1 (stepped as 0..steps), like VST3. That's fine for AU, because no AU has been released and hosts show the plugin's value text. The forked range of task-275/276 is not needed (the user, 2026-12-03).
- Alternative only if this route is blocked: the VST3 SDK's AU wrapper.

Scope:
- The instrument as a music device (aumu), with its aux output buses as AU output buses (Logic's Multi-Output).
- OpenRB-338 PCF, Distortion, Delay and Compressor as effects (aufx), stereo in and out.
- Fixed four-letter type, subtype and manufacturer codes per plugin. After the first AU release they follow the plugin-state rule (released AU states and parameter ids must keep loading).
- Build and packaging: xtask, scripts/package.sh, the macOS installer, and docs/building.md and docs/plugin.md. Find out whether one .component bundle with five components or five bundles is simpler.
- Checks:
  - Apple's auval passes for all five, locally and in CI on macOS;
  - the user's check in Logic (and GarageBand): the instrument plays with host sync, multi-out works, the effects process, the editors open and resize, state saves and loads;
  - record how Logic displays the parameter values (our text or 0..1).

Start as a spike: the instrument plus the PCF effect first (both AU kinds, host sync), then the rest.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 OpenRB-338 and the four effect plugins build as AUv2 from the same code (a CLAP build wrapped by clap-wrapper, stock nice-plug), with fixed AU codes recorded in docs/plugin.md
- [ ] #2 auval passes for all five locally and in CI on macOS
- [ ] #3 The instrument's aux outputs appear as AU output buses usable as Logic's Multi-Output
- [ ] #4 Packaging installs the AUs on macOS; docs/building.md and docs/plugin.md describe them
- [ ] #5 The user checks the instrument and the effects in Logic (play, host sync, multi-out, editors, state)
- [ ] #6 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: shelved by the user (Logic needs the latest macOS; GarageBand cannot drive the four channels from separate clips). The work is on the local branch `au`, one commit db215ce on next 7551968: cargo xtask au, clap-wrapper v0.18.0, one .component with five AUs (aumu Rb38, aufx RPcf/RDst/RDly/RCmp, manufacturer OpRb), auval -strict passing, REAPER renders equal to the VST3. That commit also files task-371 (Decide: one .component or five) and task-372 (REAPER flush-to-zero difference on the 909 stem). Open when resumed: review, the user's check in Logic (Multi-timbral, Multi-Output) or GarageBand, task-371.
<!-- SECTION:NOTES:END -->
