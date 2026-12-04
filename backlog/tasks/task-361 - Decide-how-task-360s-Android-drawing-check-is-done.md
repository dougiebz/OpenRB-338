---
id: TASK-361
title: 'Decide: how task-360''s Android drawing check is done'
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-02T16:47:00Z'
updated_date: '2026-12-02T17:22:00Z'
labels:
  - decision
  - ui
milestone: m-6
dependencies: []
references:
  - docs/web.md
priority: high
type: spike
ordinal: 329700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-360's criterion 1 asks that, without a WebGPU adapter, the page falls back to WebGL2 and draws, checked in the Android Emulator's Chrome. The fallback exists (egui-wgpu 0.37 drops WebGPU when requestAdapter() gives no adapter) and the page loads and plays there, but the installed emulator (Medium_Phone_API_37.0, Chrome 145.0.7632.218, the only system image on this Mac) cannot show any WebGL canvas, so nobody can see the drawing there:
- default GPU mode: API 37 forces software GLES (swangle); Chrome composites no WebGL canvas (a plain WebGL2 clear to green does not show, a 2D canvas does);
- -gpu host: Chrome's GPU process aborts on WebGL use ([FATAL:ui/gl/gl_version_info.cc:73] ... VERSION = ), the context is lost (the page now shows its context-lost error box), and after three crashes Chrome's browser process is killed.
Evidence: task-360's notes, docs/web.md section 7.7.

Options:
1. Check it on a real Android phone (the user, or a device the supervisor can reach over adb).
2. Download another emulator system image (e.g. API 35 or 36, whose GLES runs on the host GPU) and check there; needs the user's consent to the download.
3. Accept criterion 1 on the present evidence: the WebGL2 fallback is taken (adapter Gl), frames are drawn with no WebGL error and the song plays; the drawing is seen with ?webgl in Brave on the Mac (same panel as WebGPU).
4. Reword criterion 1 to drop the emulator.

Recommendation: 1 if a phone is at hand, else 2; 3 is acceptable since the code path is shown working in Brave's WebGL2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The user chooses how criterion 1 of task-360 is checked (a phone, another emulator image, the present evidence, or a reworded criterion)
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Not needed: in the emulator's host-GPU mode Chrome draws WebGL and the page. On 2026-12-02 the user answered "go" to closing task-361 as not needed (relayed by the supervisor, who asked the question).
<!-- SECTION:FINAL_SUMMARY:END -->
