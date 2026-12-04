---
id: TASK-362
title: >-
  Web: panel not drawn on a phone while audio plays (texture limits, silent wgpu
  errors)
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-02T17:05:00Z'
updated_date: '2026-12-02T18:46:00Z'
labels:
  - ui
milestone: m-6
dependencies:
  - TASK-360
references:
  - crates/orb-ui/src/app.rs
  - crates/orb-ui/src/web.rs
  - docs/web.md
priority: high
type: bug
ordinal: 329700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: a user report relayed by the user (2026-12-02). On a real phone in Vivaldi (mobile, and in its desktop mode) the web app loads and plays, but the panel is never drawn. Audio works, so the page, the engine and the worklet run; only the drawing fails, and the page says nothing.

Suspect [G], to confirm first: the panel's part images are rasterized at the device's pixel size (crates/orb-ui/src/app.rs, the part textures), and a texture larger than the GPU's limit fails. wgpu's WebGL2 limits, and many phones' WebGPU or WebGL2, cap max_texture_dimension_2d at 2048 or 4096. A high device pixel ratio (3 to 3.5), landscape, or a desktop-mode viewport (about 980 CSS px wide) can push panel images, or the background, past that. The failed texture is a wgpu validation error that only reaches the console, so nothing draws while the audio goes on. The Android Emulator test (task-360, 1080 px wide in portrait, DPR 2.625) drew fine.

What to do:
1. Reproduce. Use the Android Emulator (`emulator -avd Medium_Phone_API_37.0 -gpu host`; Chrome and Vivaldi are installed there; adb reverse for a local server; DevTools via adb forward tcp:9222 localabstract:chrome_devtools_remote) in landscape and desktop mode, and/or a tablet-sized virtual device with a high resolution, plus Brave on the Mac with `?webgl` (task-360) in a very large window, or with an emulated high DPR. Find the largest texture the page asks for, and the device's limit. If it doesn't reproduce, report what was tried and what else could stop the drawing (for example a WebGPU adapter that renders nothing), with evidence.
2. Fix. No texture larger than the device's limit (the adapter's or device's max_texture_dimension_2d): clamp a part's raster size to the limit and draw it scaled. The native app and the plugin, whose limits are 8192 or more, must not change.
3. Make failures visible. A wgpu uncaptured error (the device's error callback) in the web page shows in the page's error box (task-360's box) with the error text, not only in the console. One box, not one per frame.
4. Report the renderer, the limit and the largest texture in orbState() (task-360 added `renderer`).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The cause is reproduced, or the attempts are recorded with evidence; docs/web.md states it
- [x] #2 No texture exceeds the device's max_texture_dimension_2d: the panel draws in the emulator in landscape and desktop mode and on a high-resolution tablet device, and in Brave ?webgl at a large size
- [x] #3 A wgpu uncaptured error in the web page shows once in the error box with its text
- [x] #4 orbState() reports the texture limit and the largest texture; the native app and the plugin are unchanged (screenshots byte-identical at their default sizes)
- [x] #5 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Cause: done in the notes (the emulator's Chrome composites no WebGL canvas; its requestAdapter aborts the GPU process; Vivaldi draws). The phone's Vivaldi cannot be checked here; docs/web.md 7.7 says what is known and what is not.
2. Limits (crates/orb-ui/src/web.rs, web_renderer.rs; wasm only): the page creates its own wgpu device descriptor: egui-wgpu's limits, but max_texture_dimension_2d = min(8192, the adapter's), so an adapter below 8192 starts instead of failing. `?max-texture=N` lowers it further, for the checks. The part textures already follow it (capped_hint). The canvas's CSS max size keeps its drawing buffer (the surface texture) within the limit at the current DPR.
3. Uncaptured wgpu errors: Device::on_uncaptured_error in the eframe creator; the first error shows in the page's error box with its text (once), each is logged to the console.
4. orbState(): "textures": {"limit", "largest" (the largest egui texture so far, and the canvas), "canvas"}.
5. Pure parts in web_renderer.rs with native unit tests. Native app and plugin untouched (no code outside the wasm32 paths); check their screenshots byte-identical anyway.
6. Checks: Vivaldi in the emulator portrait/landscape/desktop mode, a tablet AVD if one exists, Brave ?webgl at a large size and with ?max-texture; an injected wgpu error shows the box once.
7. docs/web.md 7.7, tests, fmt, clippy (native, wasm32), cargo test --workspace, rebase, one commit.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-aa09b526ed1d39e07 (based on main be84a82)

The supervisor's new evidence (2026-12-02, relayed in the prompt; the task text's texture-limit theory is only a guess):
- The dark page reproduces locally and intermittently on current main in the Android Emulator (emulator-5554, Medium_Phone_API_37.0, -gpu host, 1080x2400 portrait): the page loads on WebGL2 ("Android Emulator OpenGL ES Translator (Apple M1 Pro)"), the WebGL context is not lost, no console errors, no GPU-process aborts reported, yet the panel stays dark (#1b1b1b), as in the phone report. Screenshot: scratchpad/emu_main_check2.png.
- In an earlier boot the same build drew the whole panel (scratchpad/emu_ours_now.png), after the user had run webglsamples.org/aquarium in the same Chrome and the page was reloaded.
- task-360's agent saw the same dark page twice in host-mode boots (its notes, "Unexplained").

First look (19:30 to 19:34 local, the supervisor's tab on :8354, which serves task-354's review build: no webglcontextlost handler, no renderer log):
- Bringing Chrome to the front reloaded the tab. The page reached "Drawing the panel", then the loading screen went away and the screen stayed dark (scratchpad/worktree-agent-aa09b526ed1d39e07/s2.png).
- The frame loop runs and draws: over 3 s, 60 blitFramebuffer to the canvas, 27,660 draw calls (a requestAnimationFrame/WebGL2 prototype counter injected over DevTools, probe1.js). readPixels on the default framebuffer in a rAF after eframe's draw gives the panel's colors (231,232,232 at the middle, dark grays elsewhere): the drawing buffer holds the panel.
- The canvas is sized: drawing buffer 1080x2127, CSS 411.4x810.3, DPR 2.625. The loading screen is display:none, the error box hidden; nothing covers the canvas. MAX_TEXTURE_SIZE 8192, MAX_RENDERBUFFER_SIZE 16384, MAX_VIEWPORT_DIMS 16384x16384: no texture-limit problem at this size.
- A green WebGL2 test canvas (200x200) added to the same page over DevTools did not show either, while a small 2D canvas and DOM text beside it did (s3.png). The aquarium tab (fps 59) showed only its grey page, no fish: no WebGL canvas was composited in this Chrome (s5.png).
- logcat: Chrome's GPU process aborted at 19:30:50.926 ("[FATAL:ui/gl/gl_version_info.cc:73] Chrome runs only on top of OpenGL ES through either ANGLE or native: VERSION = ", CrGpuMain, SIGTRAP), 0.5 s after the page logged "a hidden page plays the song" (the step just before runner.start, which creates the wgpu instance: requestAdapter, then the WebGL2 context). Console: 19:30:51.758 "A valid external Instance reference no longer exists." (Dawn's warning: the WebGPU instance's GPU process went away), 19:30:53 GL_INVALID_ENUM GetIntegerv (the new WebGL context, on the restarted GPU process). Again at 19:32:27, when my test canvas created a WebGL2 context: both contexts lost ("CONTEXT_LOST_WEBGL: loseContext"), the page kept calling into the lost context, nothing shown.
- So the supervisor's "no GPU-process aborts" was not the case in this occurrence: the abort is in logcat, not in the page's console. Hypothesis to test: the dark page is the state after a GPU-process abort, in which Chrome composites no WebGL canvas at all (the page's own drawing succeeds).

The cause in the emulator, found (19:35 to 19:41; scripts in scratchpad/worktree-agent-aa09b526ed1d39e07/: exp.sh = force-stop the browser, clear logcat, open URL with am start, wait, screencap, logcat GPU lines, page state over DevTools; t/adapter.html = a WebGL2 canvas cleared green every frame plus a 600x600 2D canvas filled red, ?gpu calls navigator.gpu.requestAdapter() first; my build served on 127.0.0.1:8362):
- Chrome 145 in this boot composites no WebGL canvas at all, whatever the page:
  - webglsamples.org/aquarium alone in a freshly started Chrome (e1_aquarium.png): fps 56, no GPU-process abort in logcat, yet only the grey page and the HTML overlay show, no fish. Chrome's own compositor output over DevTools (Page.captureScreenshot, e1_cdp.png) is the same: the WebGL canvas is missing there too, so it is not the emulator's display.
  - t/adapter.html?plain (5-line WebGL2 page, e5_plain.png): the large 2D canvas shows red, the WebGL2 canvas (339 frames drawn, context not lost) does not show.
  - Our page (this branch's build, e4_chrome_ours.png, e4_cdp.png): renderer "Gl IntegratedGpu Android Emulator OpenGL ES Translator (Apple M1 Pro)", loaded, context not lost, 59 blits and 27,199 draw calls in 3 s, readPixels gives the panel's colors, the screen and Chrome's capture are dark.
- Vivaldi in the same boot draws WebGL: aquarium with fish (e2_viv_aquarium.png) and our page's whole panel (e3_viv_ours.png; Vivaldi in desktop mode, 980x1708 CSS px, drawing buffer 2572x4485, DPR 2.625, renderer "Gl IntegratedGpu ANGLE (Google (Apple), Android Emulator OpenGL ES Translator (Apple M1 Pro), OpenGL ES 3.0)"). Chrome's renderer is the emulator's GLES directly, Vivaldi's is ANGLE on top of it.
- A second, separate Chrome defect: navigator.gpu.requestAdapter() aborts Chrome's GPU process in the emulator ([FATAL:ui/gl/gl_version_info.cc:73] ... VERSION = ) and resolves to null; t/adapter.html?gpu reproduces it (abort at 19:40:15.9, adapter null at 19:40:16.8), the ?plain page does not. Our page calls it at the start (wgpu's WebGPU detection), which is the abort the logcat shows 0.2 to 0.5 s after "a hidden page plays the song" (19:30:50, 19:39:05). Chrome restarts its GPU process and the page then draws on WebGL2; this abort is not what makes the page dark (the aquarium and the plain page are dark without it).
- So the supervisor's questions: the frame loop runs and frames are submitted (blits every frame); the canvas is sized (CSS 411x810, buffer 1080x2127, DPR 2.625, not 0x0); the surface is configured and its present reaches the drawing buffer (readPixels), but Chrome does not composite it; nothing covers the canvas (loading display:none, error box hidden); rAF keeps running; Chrome is dark, Vivaldi draws.
- Texture limits are not it: in Chrome MAX_TEXTURE_SIZE 8192, MAX_RENDERBUFFER_SIZE 16384, MAX_VIEWPORT_DIMS 16384; the panel draws in Vivaldi with a 2572x4485 canvas.

What the code does now (read, not run): egui-wgpu 0.37 (src/setup.rs, WgpuSetupCreateNew::without_display_handle) asks the device for max_texture_dimension_2d 8192 on top of downlevel_webgl2_defaults (GL) or Limits::default() (WebGPU), whatever the adapter has: on an adapter below 8192 request_device fails and the page shows its start error (not a dark page). The part textures are already capped at egui's max_texture_side, which eframe takes from the device (app.rs capped_hint, part_texture; commit 3de04b0). The canvas (the surface) is not capped: eframe's ResizeObserver sets it to the CSS size times the DPR (eframe src/web/events.rs). wgpu-core's GL backend panics on an uncaptured error (wgpu src/backend/wgpu_core.rs default_error_handler), which our panic hook shows; the browser's WebGPU backend reports uncaptured errors only to the console (nothing sets onuncapturederror: neither eframe nor egui-wgpu calls on_uncaptured_error).

New evidence from a real Android device (the user, 2026-12-02, relayed by the supervisor; top priority): the deployed page shows its start error box "OpenRB-338 could not start: Limit 'max_texture_dimension_2d' value 8192 is better than allowed 4096". So on that phone the adapter allows 4096 and request_device fails on the 8192 the page asks for.
- Where the 8192 comes from: egui-wgpu 0.37.0 src/setup.rs, WgpuSetupCreateNew::without_display_handle, device_descriptor: required_limits = { max_texture_dimension_2d: 8192, ..downlevel_webgl2_defaults() (GL) or Limits::default() (WebGPU) }, whatever the adapter has ("we want to support 4k+ displays"). eframe::WebOptions::default() takes it (WgpuConfiguration::default, wgpu_setup: WgpuSetup::without_display_handle()). Not our code: the page used WebOptions::default().
- Fix (already in this branch's plan, step 2, and written): web.rs start() wraps egui-wgpu's device descriptor and sets max_texture_dimension_2d = web_renderer::texture_limit(adapter.limits().max_texture_dimension_2d, query) = min(8192, the adapter's, ?max-texture=N), for WebGPU and WebGL2 alike. egui's max_texture_side (font atlas, eframe's input) and app.rs capped_hint (the part images) follow the device's limit.
- The debug switch for the checks is `?max-texture=N` (N >= 64).

Change (written, 19:42 to 19:50):
- web_renderer.rs: EGUI_TEXTURE_LIMIT (8192), max_texture_param (?max-texture=N, N >= 64), texture_limit(adapter, query) = min(8192, adapter, N), canvas_max_css(limit, dpr) = floor((limit - 1) / dpr), larger(a, b), uncaptured_error(text); 4 new unit tests.
- web.rs start(): always its own WgpuSetupCreateNew (GL only with ?webgl as before), wrapping egui-wgpu's device_descriptor and setting required_limits.max_texture_dimension_2d = texture_limit(adapter.limits().max_texture_dimension_2d, query). In the creator: the device's limit is logged ("OpenRB-338: texture limit: N"), clamp_canvas() runs before the first frame, Device::on_uncaptured_error -> web::uncaptured_error (the first error in the error box, the first 10 logged, gpuErrors counted). ?debug-gpu-error makes a texture of limit+1 x 1.
- web.rs per frame (renderer_frame, from web_frame): clamp_canvas() (CSS max-width/max-height, and the canvas width/height cut to the limit at once when over it) and the largest texture (egui's TextureManager::allocated() sizes and the canvas). state(): "textures":{"limit","largest","canvas"},"gpuErrors".

Failed first try: with the CSS clamp only in the frame, ?max-texture=2048 in Vivaldi desktop mode panicked: the first frame configured the surface at 2572x4485 before the CSS max took effect (uncaptured error "exceeds the limit", then wgpu's fatal "Surface is not configured for presentation" panic, the panic box). Fixed by clamping in the creator (before eframe's resize observer's first paint) and cutting canvas.width/height at once in clamp_canvas.

Checks (this branch's build on :8362; v*.png in the scratch folder; state over DevTools):
- Vivaldi, emulator portrait, desktop mode 980x1708 CSS px, DPR 2.625: default limit 8192, canvas 2572x4485, largest 8192x32 (the font atlas), no errors, panel drawn (v5_default.png). ?max-texture=4096: canvas 2572x4095 (CSS 980x1560), largest 4096x32, drawn (v6_max4096.png). ?max-texture=2048: canvas 2045x2045, largest 2048x32, drawn (v4_max2048.png).
- Vivaldi landscape (user_rotation 1; 980x281 CSS px): canvas 2572x738 at 8192 (v7) and at 4096 (v8_land_4096.png), drawn.
- High-resolution display (wm size 2160x3840, wm density 560 = DPR 3.5; only the phone AVD exists): portrait 617x940 CSS px, canvas 2160x3290 at 8192 (v9) and 4096 (v10_hires_4096.png); landscape canvas 3840x1610 at 4096 (v11_hires_land_4096.png); all drawn, no errors. wm size/density reset and rotation restored afterwards.
- ?debug-gpu-error: Vivaldi (WebGL2) box once: "Validation Error ... In Device::create_texture, label = '?debug-gpu-error' Dimension X value 8193 exceeds the limit of 8192", gpuErrors 1, the panel goes on behind (v2_err.png). Brave (WebGPU): box once with the browser's "Texture size ([Extent3D width:8193, ...]) exceeded maximum texture size ...", gpuErrors 1.
- Brave via the extension (1259x892 CSS px, DPR 2; the screen allows no larger window, resize_window refused 3000x1900): default BrowserWebGpu canvas 2518x1784 limit 8192; ?webgl Gl canvas 2518x1784, drawn; ?webgl&max-texture=2048 canvas 2046x1784, largest 2048x32, drawn (screenshot saved by the extension). Default + ?max-texture=2048 keeps limit 8192: WebGPU grants at least its default 8192 whatever is asked, so the switch works with ?webgl only (docs).
- Native app screenshots, main be84a82 against this branch (shots.sh, release builds): --screenshot sha256 eb48998f... both, --demo --screenshot f5ddf6a1... both: byte-identical. The plugin links orb-ui without `app`; web.rs is wasm32 only and the new web_renderer functions are not called natively, so its code is unchanged (no plugin screenshot tool exists).

Tests (19:55 to 20:10): cargo test --workspace 1362 passed, 0 failed, 8 ignored; cargo clippy --all-targets -- -D warnings clean; cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings clean; cargo +nightly fmt --all --check clean. main is still be84a82: no rebase needed. Cleanup: my Chrome and Vivaldi tabs on :8362 closed, adb reverse tcp:8362 and forward tcp:9223 removed, my server stopped; the supervisor's :8354 reverse and :9222 forward kept. I force-stopped the emulator's Chrome and Vivaldi for fresh starts (exp.sh); both were left running.

Criteria notes: criterion 2's emulator checks ran in Vivaldi, because the emulator's Chrome composites no WebGL canvas in this boot (see above). The 'high-resolution tablet device' is the phone AVD with wm size 2160x3840 and density 560, because no tablet AVD exists. Brave's 'large size' is the largest window the screen allows (1259x892 CSS px at DPR 2, canvas 2518x1784), plus ?max-texture=2048 to push the canvas over the limit. Criterion 4: the native app's screenshots are byte-identical. The plugin has no screenshot tool, and its code is unchanged (web.rs is wasm32-only).

Review round 1 (2026-12-02, the supervisor's send-back), what was done:
1. The commit subject was 74 characters. It is now "ui: the web page asks for the texture limit and shows GPU errors" (64).
2. docs/web.md 7.7 is narrowed or tagged:
   - The heading now reads "Chrome 145 in the API 37 emulator composited no WebGL canvas in the failing boots, the aquarium included".
   - "composites no WebGL canvas at all" is now marked as observed in that boot only.
   - The renderer strings are given as read: Vivaldi's orbState().renderer, Chrome's orbState().renderer, and Chrome's UNMASKED_RENDERER_WEBGL over DevTools. "Without ANGLE" is tagged [G].
   - The requestAdapter call path is cited: egui-wgpu 0.37.0 src/setup.rs:131 calls wgpu::util::new_instance_with_webgpu_detection, which calls is_browser_webgpu_supported at wgpu 30.0.1 src/util/init.rs:122, whose gpu.request_adapter() is at :90.
   - "WebGPU gives at least 8192" is tagged [C] for Brave (observed with ?max-texture=2048) and [G] in general.
- Criterion notes, restated: the "tablet" check was the phone AVD resized with `adb shell wm size 2160x3840` and `wm density 560` (DPR 3.5), because no tablet AVD exists. The plugin was not screenshotted, because it has no screenshot tool. Its code is isolated from the change: web.rs is built for wasm32 only, and the new web_renderer functions are not called natively.
- Criterion 2 stays checked as it is (the supervisor's instruction): the user's word on the phone comes after the deploy.

Supervisor, 2026-12-02: the user accepted the tablet check as done (the phone AVD resized with wm size 2160x3840 and density 560, DPR 3.5), answering "accept" to the supervisor's recommendation. The user's check on the real phone follows the deploy of b548bc6.

Supervisor, 2026-12-02: after the deploy of b548bc6 the user reported on the real device that had shown the 8192/4096 start error: "works on real tablet in chrome now".
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Outcome: two causes, both found.
- The real phone (the user's report, 2026-12-02): the page's start error box "Limit 'max_texture_dimension_2d' value 8192 is better than allowed 4096". egui-wgpu 0.37 asks every device for 8192 (WgpuSetupCreateNew::without_display_handle, src/setup.rs), whatever the adapter has. Fixed: the page asks for min(8192, the adapter's limit), for WebGPU and WebGL2.
- The dark page in the Android Emulator (on WebGL2, context not lost, no error) is Chrome's. In that state Chrome composites no WebGL canvas at all: the webglsamples aquarium and a five-line WebGL2 page are dark too, also in Chrome's own capture. Meanwhile the page itself draws: its frame loop runs, the canvas is sized, nothing covers it, and readPixels gives the panel. Vivaldi in the same boot draws the aquarium and the panel. A separate Chrome defect there: navigator.gpu.requestAdapter() aborts its GPU process (wgpu's detection calls it at the start). The page cannot detect either.

Changes (web page only):
- crates/orb-ui/src/web.rs: wraps egui-wgpu's device descriptor (texture_limit). clamp_canvas keeps the canvas's drawing buffer, the surface texture, within the limit: a CSS max size at the DPR, and the buffer cut at once. It runs before the first frame and in every frame. The device's uncaptured-error handler shows the first error in the error box (one box) and logs the first 10. ?max-texture=N lowers the limit for checks (works with ?webgl). ?debug-gpu-error raises a validation error on purpose. orbState() gets textures {limit, largest, canvas} and gpuErrors.
- crates/orb-ui/src/web_renderer.rs: texture_limit, max_texture_param, canvas_max_css, larger, uncaptured_error, with 4 unit tests.
- The part images and the font atlas already follow the device's limit (egui's max_texture_side; app.rs capped_hint).
- docs/web.md 7.7: the limit, the error handler, orbState, the emulator findings and the checks.

Checks:
- Vivaldi in the emulator (-gpu host): desktop mode, landscape and a high-resolution display (wm size 2160x3840, DPR 3.5), at 8192, 4096 and 2048. The panel is drawn every time, with no errors.
- Brave via the extension: WebGPU and ?webgl at 1259x892 CSS px, DPR 2, the largest window the screen takes; ?webgl&max-texture=2048 also draws.
- ?debug-gpu-error shows one box on WebGPU (Brave) and on WebGL2 (Vivaldi).
- The native app's screenshots (--screenshot, --demo --screenshot) are byte-identical to main's.

Tests: cargo test --workspace 1362 passed, 0 failed, 8 ignored; cargo clippy --all-targets -D warnings clean; cargo clippy -p orb-web --target wasm32-unknown-unknown -D warnings clean; cargo +nightly fmt --all --check clean.

Open:
- Whether the first report's dark page on the phone was the same failure is not known.
- The user's phone should be checked with the new build.

Branch worktree-agent-aa09b526ed1d39e07, one commit.
<!-- SECTION:FINAL_SUMMARY:END -->
