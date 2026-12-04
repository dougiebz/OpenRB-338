---
id: TASK-365
title: >-
  Decide: Output Routing Delay box toggled mid-song, where the echoes in flight
  go
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-03T08:16:00Z'
updated_date: '2026-12-03T08:48:00Z'
labels:
  - decision
  - player
milestone: m-7
dependencies: []
references:
  - docs/plugin.md
  - crates/orb-engine/src/delay.rs
priority: low
type: spike
ordinal: 332700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-364 gives each device of Options > Output Routing a Delay box (docs/plugin.md 13.1, "The Delay boxes"). Unchecked, the device's delay send goes to an echo line of its own whose echoes are on the device's output; checked, the send goes to the shared delay, whose echoes are in Mix-L/R. The task did not say what happens to the echoes already sounding when a Delay box changes while a song plays.

Context: a delay line holds up to 0x1FFFF samples (about 3 s) of echoes, and with feedback 127 they never die out. The shared line (the original's process-global flt_10054794) holds every channel's echoes summed: they cannot be split per channel. A separate line holds one channel's echoes. Both run with the same settings every block.

Options:
A. (implemented in task-364) Echoes ring out where they were sent. Unchecking a Delay box: new echoes go to the channel's line; the echoes already in the shared line ring out in the Mix. Checking it again: new echoes go to the shared line; the channel's line runs on with an empty send, so its echoes ring out on the device's output. A line stops (its echoes dropped) when the delay is switched off or the song changes (slot 6, msg 33). Pros: no click, no cut; symmetric; what a mixer's send routing switch does. Cons: after re-checking, the device's output carries a decaying tail (with feedback 127, forever, until the delay is switched off or the song changes).
B. Checking a Delay box cuts the channel's line at once (its echoes dropped, the output exact dry again). Unchecking behaves as in A (the shared line cannot be split). Pros: the device output is the dry tap again at once. Cons: an audible cut of the echoes on the device's track; asymmetric.
C. Checking a Delay box keeps the line running until its echoes fall below a threshold (for example 1e-6 over one delay length), then stops it. Pros: as A, and the tail ends. Cons: a threshold that is not ReBirth's; with feedback 127 the same as A.

Recommendation: A (as implemented). It never cuts sound, mirrors what the Mix does with the shared line's echoes, and the remaining tail is stopped by the delay's off switch or a song change. Changing to B or C is local to Delay::echoes and EchoLines (crates/orb-engine/src/delay.rs, process.rs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The user chooses A, B or C (or another); the outcome and date are in the final summary
- [x] #2 If not A, a follow-up task changes Delay::echoes and docs/plugin.md 13.1
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The user decided on 2026-12-03: option A (echoes ring out where they were sent), as task-364 implements it.
<!-- SECTION:FINAL_SUMMARY:END -->
