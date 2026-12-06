---
id: TASK-378
title: >-
  UI tests: File > New (App::new_now) panics in Link::fill_views in the test
  harness
status: To Do
assignee:
  - '@agent-worker'
created_date: '2026-12-04T14:24:00Z'
labels:
  - ui
  - tests
dependencies: []
references:
  - crates/orb-ui/src/app.rs
priority: low
type: bug
ordinal: 340700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-189's agent (2026-12-04) found that calling `App::new_now()` (File > New) in orb-ui's test harness panics in `Link::fill_views`, so its test had to start from the harness's empty song plus Clear instead of File > New. The real app does not hit it. Either the harness's Link lacks something the real player has (a test-only gap) or new_now depends on state that a headless App does not set up; a latent panic in fill_views is worth understanding either way.

What: reproduce it with a minimal test (a headless App from the harness in crates/orb-ui/tests, then new_now), find the cause, fix it (in the harness or in fill_views/new_now, whichever is wrong), and make File > New usable in tests. If the cause is a real code path the app could hit, say so in the notes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test calls App::new_now() on the harness's App without a panic and gets the new-song template
- [ ] #2 The cause is recorded in the notes, and whether the real app could hit it
- [ ] #3 cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->
