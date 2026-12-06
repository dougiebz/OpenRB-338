---
id: TASK-376
title: 'Classic skin: no crossfade on a mod change between 1.x and 2.0'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-12-04T12:26:00Z'
updated_date: '2026-12-04T13:40:00Z'
labels:
  - ui
dependencies: []
references:
  - crates/orb-ui/src/app.rs
  - docs/ui_spec.md
priority: medium
type: enhancement
ordinal: 339700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-04) wants the crossfade only for a skin change, View > Modern <-> View > Classic (with a 1.x or a 2.0 mod). task-368's review round added a 0.5 s fade when, in Classic, the mod changes between a 1.x and a 2.0 mod (`kit_fade`, `KitFade` in crates/orb-ui/src/app.rs, apply_theme around lines 511-539 and the draw around 1890-1941 at 40b0006; docs/ui_spec.md 27.4). That fade is to go: a mod change in Classic between a 1.x and a 2.0 mod switches at once, as a change between two 2.0 mods already does.

Keep: the Modern <-> Classic crossfade, including the whole-window fade when the panels differ in size (paint_whole, task-368) for Modern <-> 1.x Classic in both directions, and the 2.0 Modern <-> Classic fade as it is.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In View > Classic a mod change between a 1.x and a 2.0 mod (either way) switches at once, with no fade; kit_fade and its state are removed
- [x] #2 View > Modern <-> View > Classic still crossfades, the whole window for a 1.x mod, as before
- [x] #3 Tests (crates/orb-ui/tests/classic_1x.rs) and docs/ui_spec.md 27.4 match
- [x] #4 The user checks it
- [x] #5 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Remove kit_fade/KitFade/kit_fading/kit_alpha from app.rs, keep theme fade, update classic_1x.rs and ui_spec 27.4.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-ac9445b7cd2f28cd3

Removed kit_fade, KitFade, kit_alpha, kit_fading from app.rs; theme fade and paint_whole kept. classic_1x.rs: the kit-fade checks are now checks of an immediate switch (2.0, 1.x, 2.0, 1.x, 2.0 mods: no fade, whole views false). ui_spec 27.4 updated. cargo test --workspace (no FAILED), clippy -D warnings and nightly fmt --check pass. App: target/OpenRB-338.app. AC 4 is the user's check.

2026-12-04: the user checked the app built from f2bccc0 and said good (criterion 4).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
In Classic a mod change between a 1.x and a 2.0 mod now switches at once; the kit fade is removed (app.rs). The Modern/Classic crossfade, with paint_whole for 1.x, is unchanged. Tests and ui_spec 27.4 updated. cargo test --workspace, clippy and nightly fmt pass. Branch worktree-agent-ac9445b7cd2f28cd3, one commit. The user checked the app from f2bccc0 on 2026-12-04 and said good: all criteria met.
<!-- SECTION:FINAL_SUMMARY:END -->
