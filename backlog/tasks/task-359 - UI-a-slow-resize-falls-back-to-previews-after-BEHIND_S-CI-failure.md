---
id: TASK-359
title: 'UI: a slow resize falls back to previews after BEHIND_S (CI failure)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-02T14:56:00Z'
updated_date: '2026-12-02T17:10:00Z'
labels:
  - ui
milestone: m-7
dependencies: []
references:
  - crates/orb-ui/src/app.rs
  - crates/orb-plugin/tests/frame_time.rs
priority: high
type: bug
ordinal: 327700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the CI run 46906170096 on 43f968b (2026-12-02) failed on ubuntu-latest in crates/orb-plugin/tests/frame_time.rs:333, a_host_resize_never_draws_coarser_after_it_stops (task-351): "instrument: frame 138 after the stop draws coarser images". It passed on macOS and Windows in the same run, and locally.

The sequence of drawn pixel totals after the stop grows as the exact sizes arrive (620088 ... 2864335), then drops at frame 138. The likely cause [G]: the resize-settled path in crates/orb-ui/src/app.rs (line ~1251) keeps the old textures only while `now - until < BEHIND_S` (2.0 s, a wall-clock limit). On a slow machine (the CI runner rasterizing the instrument's 427 parts on a background thread), the window expires before every exact size is rasterized, and the remaining parts fall back to the first-open previews: the blurry swap the user reported in task-351, back on slow machines.

What to do:
- Remove the time cliff. After a resize settles, a part keeps drawing its old texture, scaled, until its exact size is in the cache, however long that takes. No preview after a resize, ever. If a bound is needed (a part whose old texture is gone), use a non-time condition, and document it.
- Confirm the cause first (reproduce it, for example by slowing the background rasterization in a test build, or by running the test under load) and record it in the notes.
- The test must be deterministic: it must not depend on wall-clock speed. Make it fail on the old code with a slowed rasterization, and pass on the new one.
- Keep everything else from task-351: no preview or placeholder after a resize, the reopen fully painted in one frame, the web build unchanged (the cache is native only).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 After a resize settles, parts keep their old scaled textures until their exact sizes are rasterized, with no wall-clock limit; no preview appears even when rasterization is slow (test with a slowed rasterizer)
- [x] #2 a_host_resize_never_draws_coarser_after_it_stops is deterministic and passes on all CI platforms
- [x] #3 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Confirm the cause: add test hooks to orb-ui (hold the background rasterization, count the background raster threads in flight), make a_host_resize_never_draws_coarser_after_it_stops hold the background rasterization through more than BEHIND_S of egui time after the stop, and run it on the old part_texture: it must fail with a preview (coarser) frame. Also run the unchanged test under CPU load to reproduce the CI failure naturally.
2. Fix in crates/orb-ui/src/app.rs (native only): remove BEHIND_S. A resize starts a settling phase (PartTextures::settling) that ends at the first pass in which no part drew from its old texture (every part drawn has its exact size), not after a time. While settling, a part missing at its size draws its old texture, scaled, and its size is rasterized behind it (flush_behind). Bounds without time: a part with no kept old texture takes the normal path (as before); a size whose background rasterization failed is marked failed and takes the normal path, so it is not retried every frame.
3. Make the test deterministic: it waits for the background rasterizations by count (not by frames or sleeps), holds them for 240 frames (4 s of egui time) after the stop, then releases them and waits until none is in flight and the images are stable.
4. Docs: the comments in app.rs; the task notes with the evidence.
5. Run the test many times in a row and under CPU load; nightly fmt, clippy (native and wasm32 orb-web), cargo test --workspace; rebase; one commit.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-abd9cc239d77bfb18 (worktree .claude/worktrees/agent-abd9cc239d77bfb18), from main d6cabc4.

Cause confirmed (on main d6cabc4's part_texture, crates/orb-ui/src/app.rs:1251 `now - until < BEHIND_S`).
- `now` and `until` are egui input time, so the cliff is in frames in the test: the stop's frames are 1/60 s apart, `until` = the last size change + RESIZE_SETTLE_S (0.3 s), so a part still waiting for its exact size at frame (0.3 + 2.0) * 60 = 138 after the stop leaves the old texture and takes the normal path (a placeholder rasterized in the frame, with a preview at PREVIEW_DENSITY since more than PREVIEW_MIN_PARTS parts miss). The CI failure is at frame 138: the instrument's 427 parts were still not all in the cache 138 frames after the stop on the ubuntu-latest runner (2435404 pixels at frame 138 after 3194120).
- Reproduced without a slow machine: added orb_ui::app::hold_background_rasters (the background raster threads wait while held) and background_rasters (the count in flight); the test holds the background rasterization for 240 frames after the stop. On the old part_texture: "Delay: frame 138 after the stop draws coarser images: [(165479, 0) x 137, (77701, 0)]": the same frame 138 as CI, the drop being the previews.
- Not reproduced naturally on this Mac (M-series, 10 cores): the unchanged test passed 5 of 5 with 30 busy loops and 3 of 3 with 120 busy loops (scratch load.sh: N busy bash loops per core while the test binary runs); the background batch here finishes well within 138 frames.

Fix (crates/orb-ui/src/app.rs, native only):
- BEHIND_S removed. PartTextures::settle(pass, resizing): a resize sets `settling`; it ends at the first pass in which no part drew from an old texture (every part drawn had a texture of its size), checked when the next pass draws its first part. A pass drawing no part leaves it. part_texture's behind path now runs while `settling`, with no time limit.
- Non-time bounds: a part with no kept texture (none drawn for PART_TEXTURE_FRAMES passes) takes the normal path, as before; a size whose background rasterization failed is kept in BEHIND as failed (BEHIND is now a map: false = in flight, true = failed) and takes the normal path, so a broken SVG is not re-rasterized every frame and the settling ends.
- Test hooks (doc(hidden), native): spawn_background counts the background raster threads (flush_behind's and the preview refinement of flush_threads) in background_rasters(); hold_background_rasters(bool) makes them wait before they start.

Second defect found by the repeated runs (with the cliff gone): 49 of 50 idle runs passed; run 26 failed "instrument: frame 285 after the stop draws coarser images", 3312933 -> 3295335 pixels (-0.53%, just past the 0.5% tolerance), not a preview. Cause: the behind path drew `last_size`, the size of the part's URI rasterized last; an SVG drawn at several sizes in the panel (the same knob at a few rect roundings) switches all its instances to whichever size came in last, so an instance can go from a bigger texture to a smaller one. Confirmed with a temporary eprintln in the chooser: e.g. uri 101630b5e wants [40, 60] with kept sizes (29, 44) and (29, 43); 10162b7ad has four kept sizes (48, 40), (49, 40), (49, 41), (48, 41). Fix: PartTextures::best_old(uri, want): of the part's kept sizes (an index `kept`, rebuilt at each sweep), the one with the most pixels up to `want` in each direction, then the fewest beyond. Candidates only grow while the settling goes on (each instance's choice is drawn every pass, so not swept), so an instance never gets coarser. The resize-in-progress path (`found` with last_size) and the web page are unchanged.

Web: every change outside cfg(not(target_arch = "wasm32")) is a comment or the removal of the unused pub const BEHIND_S; PartTextures::get keeps its code (the `kept` rebuild is in a native-only block inside it).

Test (crates/orb-plugin/tests/frame_time.rs): the open and the end wait for the background rasterizations by count (until_final: no rasterization in flight before a frame, no placeholder, the same images as the frame before; a 300 s wall-clock guard only fails a hang), no sleeps decide anything; the stop holds the background rasterization for HELD_FRAMES = 240 frames (4 s of egui time). Old code: fails at frame 138 (see above). New code: Delay 697 frames after the stop, 165479 -> 1826729 pixels; instrument about 285 frames, 2224450 -> 4158661 pixels.
docs/plugin.md (the resize section of task-351) updated: no time limit, the bounds, best_old, the test's hold.

Runs of the final test (scratch load.sh: the test binary run N times in a row while LOAD x 10 busy shell loops run on the 10-core Mac):
- best_old with the sweep split out (functionally the final code): 100 of 100 idle.
- final code: 30 of 30 with 30 busy loops, 10 of 10 with 120 busy loops, 100 of 100 idle.
- before best_old (cliff removed only): 49 of 50 idle (the 0.53% drop above).
Checks: cargo +nightly fmt --all --check clean; cargo clippy --all-targets -- -D warnings clean; cargo clippy --locked --target wasm32-unknown-unknown -p orb-web --all-targets -- -D warnings clean; cargo test --workspace: every test binary ok, 0 failed.
Main had not moved since d6cabc4 (no rebase needed); git diff main --stat lists only the task file, crates/orb-ui/src/app.rs, crates/orb-plugin/tests/frame_time.rs and docs/plugin.md.

Review round 1 (send back, five defects), fixed in the amended commit:
1. A panic in a background rasterization left the count up and its BEHIND sizes in flight, so the settling never ended. Now spawn_background counts the thread out through a drop guard (Counted), and flush_behind moves a BehindGuard (its job's keys and the context) into the work: if the work is dropped without finishing (a panic before it runs or in raster_all), the guard marks the keys failed and asks for a frame. The flush_threads refinement asks for its frame through a drop guard (Repaint) too, and is counted out by the same Counted. New hidden hooks: panic_background_rasters (the background threads panic before their work) and resize_settling(ctx). New test crates/orb-plugin/tests/resize_panic.rs (a binary of its own, since the hook is process-wide): it settles the Delay's editor, drags it with the rasterization held, makes the stop's jobs panic, and requires the count back to 0 and the settling ended. It passes (settled 3 frames after the panic). Checked against each guard taken out (limit cut to 5 s for the check): without the counting guard "after the panic: 2 in flight, settling false (3323 frames)"; without the failure marking "0 in flight, settling true (3683 frames)": both fail.
2. docs/plugin.md: the sentence now says the test simulates a slow machine on any machine by holding the background rasterization; the panic guards and their test are described.
3. best_old's choice ends with a tie-break on (w, h) (the widest, then the tallest), so equal candidates (40 x 60 and 60 x 40 for 50 x 50) do not depend on the HashMap order of `kept`.
4. part_texture locks BEHIND only after best_old returns a texture.
5. frame_time.rs until_final: the count must be 0 before the frame and after it (a frame that starts a job does not end the wait).

Round 1 checks: cargo +nightly fmt --all --check clean; cargo clippy --all-targets -- -D warnings clean; cargo clippy --locked --target wasm32-unknown-unknown -p orb-web --all-targets -- -D warnings clean; cargo test --workspace exit 0 (137 test binaries ok, 1355 tests passed, 0 failed); the resize test 30 of 30 runs in a row idle and 10 of 10 with 30 busy loops on 10 cores; resize_panic passes.

Supervisor, 2026-12-02: CI run 46923739841 on be0ca18 passed on every platform (clippy and test on ubuntu, windows and macos; the macOS plugin validators after a rerun for a runner shortage). Criterion 2 is confirmed.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Cause confirmed: the post-resize "behind" path (crates/orb-ui/src/app.rs, part_texture) kept the old textures only while `now - until < BEHIND_S` (2 s of egui time). In the test the frames are 1/60 s apart, so the cliff is at frame (0.3 + 2.0) * 60 = 138 after the stop, the exact frame of the CI failure: on the slow Linux runner the instrument's 427 parts were not all rasterized by then and the rest fell back to the previews. Reproduced on any machine by holding the background rasterization (new test hook): the old code fails at frame 138 (Delay 165479 -> 77701 pixels).

Fix (native only; the web page's code is unchanged after cfg):
- BEHIND_S removed. PartTextures::settle: a resize starts a settling that ends at the first pass in which every part drawn had a texture of its size. No time limit. Non-time bounds: a part with no kept texture, or whose size failed to rasterize (now recorded as failed in BEHIND), takes the normal path.
- PartTextures::best_old: a part drawn at several sizes (the same SVG at a few rect roundings) draws the sharpest of its kept sizes at the size it wants, not the SVG's last rasterized size, which made an instance coarser when another instance's size came in (found by the repeated runs: 1 of 50 failed with a -0.53% frame).
- A background rasterization that panics is counted out (drop guard) and marks its sizes failed (BehindGuard), so the settling still ends (review round 1; crates/orb-plugin/tests/resize_panic.rs).
- Test hooks orb_ui::app::background_rasters (count in flight), hold_background_rasters, panic_background_rasters and resize_settling (doc(hidden)).
- a_host_resize_never_draws_coarser_after_it_stops is deterministic: it waits for the background rasterizations by count, holds them for 240 frames (4 s of egui time) after the stop, then lets them go.
- docs/plugin.md updated.

Tests: the resize test 100 of 100 idle, 30 of 30 with 30 busy loops, 10 of 10 with 120 busy loops (10 cores); nightly fmt, clippy native and wasm32 orb-web clean; cargo test --workspace all pass.
Branch worktree-agent-abd9cc239d77bfb18, one commit on d6cabc4 (amended for review round 1).
<!-- SECTION:FINAL_SUMMARY:END -->
