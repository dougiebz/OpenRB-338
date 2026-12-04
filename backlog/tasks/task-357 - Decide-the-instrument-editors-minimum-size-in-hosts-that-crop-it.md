---
id: TASK-357
title: 'Decide: the instrument editor''s minimum size in hosts that crop it'
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-02T11:09:00Z'
updated_date: '2026-12-02T12:50:00Z'
labels:
  - decision
  - player
dependencies: []
references:
  - docs/plugin.md
priority: low
type: spike
ordinal: 325700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: in the user's check of 2026-12-02 (task-351), REAPER's FX chain window, made smaller by hand than an effect editor's minimum (then 480 x 280), cropped the editor: the section off to the right and cut off. REAPER keeps its FX window's plugin area at the size the user drags to and sets the editor to the answer of checkSizeConstraint, which nice-plug routes to OrbHandle::adjust_size and which raises the size to the editor's minimum; the larger view is then cropped by REAPER's area (task-234 saw the same with a larger answer, docs/plugin.md section 10). task-351 lowered the effect editors' minimum to 120 x 120 (the section scaled into any size; checked by eye in REAPER at 140 x 140 to 700 x 800, docs/plugin.md 14.1).

The instrument's editor keeps its minimum of 536 x 485 (orb_ui::layout::MIN_WINDOW_W/H, task-297: every window the user cannot resize, the pattern editors, the dialogs, fits in it), so in a REAPER FX window smaller than that it is cropped the same way. The drag itself was not scripted (no accessibility permission for the agent); the mechanism is the same.

Options:
A. Keep 536 x 485: the instrument is cropped in a smaller FX window (the user enlarges the window).
B. Lower the instrument's minimum (for example to the panel at a quarter and the menu bar, about 200 x 180): the panel is letterboxed and scaled into any size REAPER gives; the windows that do not resize (pattern editors, dialogs) are cut off in a window smaller than they are, until the user enlarges it.
C. B, and make those windows scale down or scroll in a small editor.

Recommendation: B. A floating FX window can always be enlarged, and the panel itself, which is what the user sees most, stays whole at any size; C is more work for a rare case.

Context not in the code: task-351's notes (2026-12-02 round) and docs/plugin.md 14.1 "Why the minimum is small".
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The user decided on 2026-12-02: option A. The instrument's editor keeps its minimum of 536 x 485 (orb_ui::layout::MIN_WINDOW_W/H, task-297). In a host window smaller than that, the editor is cropped, and the user enlarges the window.
<!-- SECTION:FINAL_SUMMARY:END -->
