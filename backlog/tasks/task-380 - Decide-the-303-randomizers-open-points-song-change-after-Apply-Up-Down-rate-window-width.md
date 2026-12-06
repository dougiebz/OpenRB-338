---
id: TASK-380
title: >-
  Decide: the 303 randomizer's open points (song change, after Apply, Up/Down
  rate, window width)
status: To Do
assignee:
  - '@pingw33n'
created_date: '2026-12-04T16:16:00Z'
updated_date: '2026-12-04T17:42:00Z'
labels:
  - decision
  - ui
dependencies: []
references:
  - crates/orb-ui/src/randomizer.rs
  - docs/ui_spec.md
priority: medium
type: spike
ordinal: 342700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Context: task-379 built the 303 pattern editor's randomizer panel to the user's design of 2026-12-04 (docs/ui_spec.md section 23.1). The design left a few points open; task-379 implemented the recommendation of each, listed here for the user to confirm or change. Code: crates/orb-ui/src/randomizer.rs, crates/orb-ui/src/pattern_editor.rs.

1. A new song (File > New, Open, a plugin state or song load) closes the randomizer panel (the settings stay). Options: (a) close it [implemented]; (b) keep it open and put the overlay on the new song's pattern at once. Recommendation: (a): a freshly opened song is heard as saved, and no overlay is ever on a song the user did not ask it for.

2. After Apply the overlay rests on the applied pattern until the settings, the roll or the editor's pattern change. Options: (a) rest [implemented]; (b) keep the overlay live on the new base (Random gives the same pattern again, but Alter would at once alter the applied pattern a second time, so what plays changes on Apply); (c) close the panel on Apply. Recommendation: (a).

3. Random's Up and Down "follow the Note amount on the note steps": implemented as on when the step's number is below Note amount x 0.25 for one row (about 1 note in 4 at 100%, pull request 9's rate), x 0.5 split between them when both rows are highlighted. Option: use the Note amount itself (100% = every note step gets an Up or a Down). Recommendation: the 0.25 line, as implemented.

4. Alter's note row: the notes move (note with rest) when any note row is highlighted; which rows are highlighted does not filter the steps. Option: only steps whose note is a highlighted row take part. Recommendation: as implemented (Alter moves what is there; the highlight is Random's pool).

5. The panel's defaults (no settings in the file): Random, the Minor scale, Accent and Slide highlighted, Note 100%, Accent and Slide 25%. Recommendation: keep.

6. The window's width: the panel is 96 points wide so the expanded 303 editor (about 604 points) fits the panel's native 624-point width, but not the smallest main window (536 points, crates/orb-ui/src/layout.rs MIN_WINDOW_W, whose rule is that every window the user cannot resize fits it): there egui moves the window to the left edge and its right part (about 70 points of the panel, and the title bar's close button) is cut off until the main window is widened. Options: (a) accept: the panel is an opt-in widening and the main window is rarely that small [implemented]; (b) raise MIN_WINDOW_W to about 628; (c) lay the panel out below the grid when the main window is narrow. Recommendation: (a).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The user confirms or changes each of the six points; a change becomes a follow-up task
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: the user decided point 4 (Alter's note row): the highlighted note rows filter. Only rests and notes on highlighted rows take part; a note on an unhighlighted row keeps its step, and the shuffle cycle runs over the remaining steps. The Note row still takes part only when at least one note row is highlighted; Up/Down (flags) are not filtered. Implemented in task-379 (randomizer.rs alter(), docs/ui_spec.md 23.1, unit test alter_moves_only_rests_and_notes_on_highlighted_rows). Points 1-3, 5 and 6 are still open.

Point 7 (added 2026-12-04 from task-379's review): the randomizer changes an unhighlighted Up or Down row in one case. Random with only Up highlighted clears Down where it sets an Up (and the reverse), and Alter's exclusivity pass does the same where an Up or Down moved in alone (crates/orb-ui/src/randomizer.rs random() and alter()). Options: (a) clear the other flag, as now [implemented]; (b) never touch an unhighlighted row, so a step may end with both Up and Down set. With both set, the 303 cancels them: the note plays at its own octave (docs/ui_spec.md section 23, 'both set cancel each other', section 5, manual page 45), so (b) would silently undo the Up or Down the randomizer just set. Recommendation: (a), because the step then plays the octave shift the randomizer chose. docs/ui_spec.md 23.1 states the exception.
<!-- SECTION:NOTES:END -->
