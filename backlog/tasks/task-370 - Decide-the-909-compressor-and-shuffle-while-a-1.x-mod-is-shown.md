---
id: TASK-370
title: 'Decide: the 909, compressor and shuffle while a 1.x mod is shown'
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-04T08:50:00Z'
updated_date: '2026-12-04T10:05:00Z'
labels:
  - decision
  - ui
dependencies: []
references:
  - docs/ui_spec.md
  - crates/orb-ui/src/skin/classic.rs
priority: low
type: spike
ordinal: 336700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-368 draws a mod named "(1.x) ..." in the classic skin with ReBirth 1.x's panel (docs/ui_spec.md section 27). That panel has no 909, no compressor, no shuffle (transport knob and pattern buttons) and no distortion SHAPE knob, and only three rows. A song still holds all of them, so the user must decide what they do while such a mod is shown, and how the user gets at them.

Options:
A. Hidden only (implemented by task-368, the recommendation): everything plays from the song as before; the controls are simply not drawn and take no clicks. Their keyboard shortcuts keep working (the skin layer's rule: a control a skin lacks keeps its keys), the 909 and pattern editors (Edit menu) still open, and View > Modern or any 2.0 mod shows them. A song sounds the same whatever mod is shown, as with every mod today.
B. Silenced: while a 1.x mod is shown, the 909 is muted, the compressor and shuffle are bypassed and SHAPE is held at its neutral value, as ReBirth 1.x would play the song. The sound then depends on the look; saving would keep the song's values. Needs engine-side state that the original 2.0 never had, and a song made with a 1.x mod in 2.0 would sound different in orb than in the original.
C. Switch back: a song that uses the 909 or the compressor (non-empty 909 patterns, the compressor on) is drawn with the 2.0 panel even with a 1.x mod, perhaps with a notice.
D. A or B plus a visible hint on the 1.x panel (a small badge or status-line note "909 and COMP hidden: View > Modern") when the song uses them.

Recommendation: A. It changes no sound, needs no new state, and matches what the original 2.0 itself does with a 1.x mod (it plays the whole song; only the bitmaps differ). D's hint could follow if the user finds the hidden 909 confusing in use.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The user picks an option (A hidden only, B silenced, C switch back, D a hint)
- [ ] #2 The decision is recorded in docs/ui_spec.md section 27 and, if it is not A, a follow-up task implements it
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The user decided on 2026-12-04: option A (the 909, compressor, shuffle and the distortion's SHAPE keep playing from the song and keep their keys, but are not drawn and take no clicks while a 1.x mod is shown), as task-368 implements it.
<!-- SECTION:FINAL_SUMMARY:END -->
