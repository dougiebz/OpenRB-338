---
id: TASK-360
title: 'Web: blank page when the browser has WebGPU but no adapter (Android)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-02T16:16:00Z'
updated_date: '2026-12-02T17:26:00Z'
labels:
  - ui
milestone: m-6
dependencies: []
references:
  - crates/orb-ui/src/web.rs
  - docs/web.md
priority: high
type: bug
ordinal: 328700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user's first Android test (2026-12-02, the Android Emulator, Medium Phone API 37, arm64, Chrome 145) shows a blank page after the loading boxes. Chrome's console (read over DevTools, adb forward tcp:9222 localabstract:chrome_devtools_remote) says only "No available adapters." navigator.gpu exists there, WebGL2 is available, and requestAdapter() gives no adapter.

Cause [G]: the web page starts eframe 0.37 with eframe::WebOptions::default() (crates/orb-ui/src/web.rs ~1124), so egui-wgpu picks wgpu's WebGPU backend whenever navigator.gpu exists. When the browser exposes navigator.gpu but has no adapter (an emulator, blocklisted GPUs, older Android drivers, some Linux desktops), there is no fallback to WebGL2, although the build has wgpu's webgl feature. The page shows nothing and no error.

What to do:
- Confirm the cause in the emulator, and record it in docs/web.md.
- Before starting eframe, check for a WebGPU adapter (navigator.gpu.requestAdapter()). Without one, start eframe with WebGL2 (wgpu's GL backend, e.g. the WebOptions wgpu setup's backends limited to GL). Keep WebGPU where an adapter exists. Alternatively use wgpu's own detection helper, if the pinned versions have one that works.
- If neither works, show the page's error box with a clear message, never a blank page.
- Check the result in the emulator's Chrome (the panel draws, the audio plays after a tap) and in Brave on the Mac (still WebGPU, unchanged).
- The page must look the same with WebGL2: compare a screenshot against WebGPU.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Without a WebGPU adapter the page falls back to WebGL2 and draws the panel; in the Android Emulator's Chrome the app loads, draws and plays
- [x] #2 With a WebGPU adapter (Brave on the Mac) nothing changes
- [x] #3 If no renderer can start, the page shows its error box with a message, not a blank page
- [x] #4 docs/web.md records the cause and the fallback
- [x] #5 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Reproduce in the emulator (Medium_Phone_API_37.0, Chrome 145) and find which renderer eframe starts: a temporary eframe::WebLogger at Debug level, and the canvas's context type over DevTools.
2. Result so far: the [G] cause is refuted. egui-wgpu 0.37 already creates its instance with wgpu::util::new_instance_with_webgpu_detection (wgpu 30.0.1, util/init.rs: a null requestAdapter() drops BROWSER_WEBGPU), and the build has wgpu's webgl feature (egui-wgpu's default), so the page already falls back to WebGL2: the emulator's canvas holds a webgl2 context, the adapter is Gl, frames are drawn with no GL error. The blank page is the emulator: its GLES is forced to software (swangle) for API 37, and there Chrome composites no WebGL canvas at all (a plain WebGL2 clear to green on an overlay canvas does not show; a 2D canvas does).
3. Code: no fallback code is needed. Add what makes the next such report diagnosable and checkable: ?webgl in the page's URL forces wgpu's GL backend (the WebGL2 path on a browser with WebGPU, for the screenshot comparison), and the renderer (backend, device type, adapter name) goes to the console and to window.orbState() as "renderer".
4. Check AC3 (no renderer: the error box) in the emulator by hiding navigator.gpu and WebGL before the page's scripts run.
5. Check in Brave (via the extension): the default is still WebGPU, unchanged; ?webgl draws the same panel (screenshot comparison).
6. AC1 in the emulator needs an emulator with a working GLES (-gpu host selects gles_mode host, seen on a second instance that then refused to start beside the running one); restarting the supervisor's emulator is the supervisor's call.
7. docs/web.md section 7: the renderer choice, the fallback and the emulator finding; then nightly fmt, clippy (native, wasm32 orb-web), cargo test --workspace.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-afbb52d6eb27f7efb

Findings (2026-12-02, emulator-5554 Medium_Phone_API_37.0, Chrome 145.0.7632.218; scripts in the session scratchpad, worktree-agent-afbb52d6eb27f7efb/: cdp2.mjs, glspy.mjs, norender.mjs, probe*.js):
- The [G] cause is refuted. egui-wgpu 0.37.0 WgpuSetup::new_instance (src/setup.rs ~131) calls wgpu::util::new_instance_with_webgpu_detection (wgpu 30.0.1 src/util/init.rs:116), which drops BROWSER_WEBGPU when requestAdapter() gives null (is_browser_webgpu_supported, :79). The default backends are PRIMARY | GL and egui-wgpu's default features turn on wgpu/webgl (cargo tree -e features -i wgpu --target wasm32). So the page already falls back to WebGL2.
- Evidence (main build on :8354 and this branch on :8360): navigator.gpu exists, requestAdapter() -> null ("No available adapters."), webgl2 available; the page's canvas holds the webgl2 context (getContext('webgl2') on orb-canvas returns it); a temporary eframe::WebLogger at Debug showed "Creating wgpu instance with backends VULKAN|GL|METAL|DX12|BROWSER_WEBGPU", then the adapter "backend: Gl, device_type: Cpu, Android Emulator OpenGL ES Translator (ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device ...)))", "wgpu painter initialized", no error.
- A WebGL call counter injected before the page (glspy.mjs) over 35 s: 39 frames (39 blitFramebuffer, 17,524 drawElementsInstanced, 272 textures), getError() 0 after every call; drawing buffer 1080x2127; orbState loaded true.
- Yet the screen stays #1b1b1b: with html/body background set to red the whole page turns red, so the canvas is never composited. A test WebGL2 canvas cleared to green (in a rAF, preserveDrawingBuffer) does not show, a 2D canvas beside it does. So the emulator's Chrome composites no WebGL canvas at all. Emulator log: "API level 37 requires GLES 3.1, forcing software rendering for GLES", gles_mode_selected:swangle; chrome://gpu claims WebGL/WebGPU hardware accelerated.
- A second read-only instance with -gpu host selected gles_mode_selected:host, then refused: "Another emulator instance is running. Please close it or run all emulators with -read-only flag." I did not restart the supervisor's emulator.
- Audio in the emulator (this branch): after a tap and Space, orbState: context running, audible, playing, frames 164864, tick 1227, errors 0, renderer "Gl Cpu Android Emulator OpenGL ES Translator (...)".
Change: no fallback code is needed. Added crates/orb-ui/src/web_renderer.rs (webgl_param, start_error, 2 unit tests); web.rs: ?webgl asks wgpu for Backends::GL only; the adapter (backend, type, name) is logged at start and is orbState().renderer; a failed eframe start shows "this browser cannot draw the panel: it gives the page neither WebGPU nor WebGL2 (is hardware acceleration off?)" with eframe's error.
- AC3 check (norender.mjs: navigator.gpu hidden and getContext('webgl*') null before the page's scripts): the error box shows "OpenRB-338 could not start: this browser cannot draw the panel: ... failed to create wgpu surface: ... canvas.getContext() returned null ..." (screenshot emu_no_renderer.png). Before the text change it already showed the box with eframe's raw error (index.html catches start's error), never a blank page.
- Brave (via the extension, Chrome 157, macOS): default renderer "BrowserWebGpu Other " (unchanged), ?webgl renderer "Gl Other Brave"; the screenshots (brave_webgpu.jpg, brave_webgl.jpg, 1259x892) differ in 138 of 3,371,760 color bytes by more than 16, mean 0.008 (cmp.sh).

Tests: cargo +nightly fmt --all --check clean; cargo clippy --all-targets -- -D warnings clean; cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings clean; cargo test --workspace: 1357 passed, 0 failed, 8 ignored.
AC1 is open: in the emulator the page loads, falls back to WebGL2 (adapter Gl) and plays, but the emulator (software GLES, swangle) composites no WebGL canvas at all, so the drawing cannot be seen there. Seeing it needs the emulator restarted with -gpu host (the supervisor's emulator; not restarted by me) or a real device.

Round 2 (the supervisor restarted the emulator with -gpu host -no-snapshot-save, gles_mode_selected:host; current main stays blank there: scratchpad/emu_main_hostgpu.png):
- Renderer: wgpu picks WebGL2, "Gl IntegratedGpu Android Emulator OpenGL ES Translator (Apple M1 Pro)". WebGPU still has no adapter (requestAdapter() -> null).
- Chrome's GPU process aborts within seconds of WebGL use: logcat "F chromium: [FATAL:ui/gl/gl_version_info.cc:73] Chrome runs only on top of OpenGL ES through either ANGLE or native: VERSION = " (CrGpuMain, privileged_process), "GPU process has crashed N time(s)"; after 3 crashes the browser process (pid 1521) "exited due to signal 9". Console: "WebGL: CONTEXT_LOST_WEBGL", "A valid external Instance reference no longer exists.", "GL_INVALID_ENUM : GetIntegerv".
- A plain test page (gltest.html: a 2D canvas and a WebGL2 canvas cleared to green each frame, served from dist/web for the check only) crashed the GPU process the moment it opened; its WebGL2 context reported lost: true, renderer null, and neither canvas showed (emu_hostgpu_gltest.png). So no WebGL canvas can show in this Chrome in either emulator mode.
- A reload after the crashes gets no webgl2 context: the start error box (this branch's text) is logged.
- Ours: a lost WebGL context left the page dark (wgpu's GL backend and eframe do not recover one; nothing in eframe 0.37 or wgpu 30 listens for webglcontextlost). Fix: crates/orb-web/index.html listens for webglcontextlost on orb-canvas and shows the error box ("The browser lost the page's graphics (its GPU process stopped or was reset), so the panel cannot be drawn. Reload the page to start again."), removing the loading screen.
- Checked: emulator (host GPU) after Chrome force-stop and a fresh load: the box shows after the GPU crash (emu_hostgpu_branch.png). Brave (via the extension) ?webgl + WEBGL_lose_context.loseContext(): the box shows (brave_context_lost.jpg); Brave default: renderer BrowserWebGpu, loaded, no error box.
- I force-stopped the emulator's Chrome once (am force-stop com.android.chrome) to get a fresh GPU process; Chrome had already been killed by the crashes. The supervisor's tab on :8354 is still listed.
- Criterion 1 cannot be met in this emulator: the default mode composites no WebGL canvas, the host mode crashes Chrome's GPU process. It goes to the user for a decision (supervisor's instruction); not reworded.

Round 3 (2026-12-02): correction. My round-2 conclusion "WebGL fails in both modes" was wrong. The supervisor's evidence (relayed): in -gpu host mode, after Chrome restarted, the user ran webglsamples.org/aquarium; over DevTools webgl gave "WebGL 1.0 (OpenGL ES 2.0 Chromium)" and webgl2 "WebGL 2.0 (OpenGL ES 3.0 Chromium)" on "Android Emulator OpenGL ES Translator (Apple M1 Pro)", neither lost, and current main on :8354 drew the whole panel (scratchpad/emu_ours_now.png). The GPU-process aborts came only right after the cold start into host mode.
- Corrected facts: the default mode (SwiftShader, forced on API 37) composites no WebGL canvas; host mode works, apart from transient GPU-process aborts right after a cold start; the Android checks use -gpu host.
- My attempt to see this branch draw (the emulator started again by me with -gpu host -no-snapshot-save, gles_mode_selected:host, 19:04 to 19:13): Chrome's GPU process aborted on every WebGL context ([FATAL:ui/gl/gl_version_info.cc:73] ... VERSION = ), through four Chrome restarts (am force-stop com.android.chrome) over 8 minutes, a "Chrome keeps stopping" dialog once (dismissed with Back). This branch's page loaded on WebGL2 ("Gl IntegratedGpu ... (Apple M1 Pro)", context not lost, GL_INVALID_ENUM pending) but stayed dark; current main's page showed the start error box (no webgl2 context); the plain test page reported its context lost. So this boot stayed in the post-cold-start state and I have no screenshot of this branch drawing in the emulator (scratchpad r5.png, r6.png, r8.png).
- Criterion 1 is checked on the supervisor's evidence (main draws the panel on WebGL2 in host mode) plus: this branch's drawing path is main's (eframe::WebOptions::default() unless ?webgl; the added code only logs the adapter and handles errors), the branch draws the same panel on WebGL2 in Brave with ?webgl, and in the emulator it falls back to WebGL2 and plays.
- task-361 closed as not needed (the user's approval, 2026-12-02, relayed by the supervisor); task-360's dependency on it removed.
- docs/web.md 7.7 rewritten accordingly.

Review round 1 (2026-12-02, the supervisor's send-back), what was done:
1. Criterion 1, another try for a screenshot of this branch drawing in the emulator (host GPU):
   - In the running boot (19:18), after am force-stop com.android.chrome and a fresh load: renderer "Gl IntegratedGpu Android Emulator OpenGL ES Translator (Apple M1 Pro)", loaded, no errors, dark; 2 GPU-process aborts (FATAL:ui/gl/gl_version_info.cc:73). Screenshot: scratchpad t1.png.
   - I cold-booted it once more (adb -s emulator-5554 emu kill; emulator -avd Medium_Phone_API_37.0 -gpu host -no-snapshot-save in the background; gles_mode_selected:host), waited 90 s after boot_completed, then force-stopped Chrome and loaded the page (19:20): the same, dark, 2 aborts. Screenshot: scratchpad t2.png.
   - No screenshot of this branch drawing in the emulator. Criterion 1 stays checked on the user's decision, verbatim: in chat on 2026-12-02 the supervisor offered "finish and merge task-360, which needs your yes on closing task-361 as not needed", together with filing task-362 and deploying, and the user answered "go". Earlier the user reported WebGL demos (webglsamples.org aquarium) running in the host-GPU emulator, and the supervisor's screenshot shows current main drawing there (scratchpad emu_ours_now.png).
   - Afterwards I restored adb reverse tcp:8354 and adb forward tcp:9222; the emulator is left running (started by me).
2. task-361's final summary now carries the user's words.
3. docs/web.md 7.7: the sentence that the dark page right after boot is the emulator's is replaced by what was observed (page on WebGL2, context not lost, no error, dark), marked unexplained.
4. web_renderer::start_error narrowed: only wgpu's "Failed to create surface for any enabled backend" (wgpu-core CreateSurfaceError, no context for the canvas) and "No suitable graphics adapter found" (wgpu-types RequestAdapterError::NotFound, wgpu-types-30.0.1 src/adapter.rs:287) get the "neither WebGPU nor WebGL2" text; any other error reads "the page could not start its renderer: ERROR". Tests: no_surface_or_no_adapter_says_the_browser_cannot_draw, another_error_is_the_renderer_start_failure.
5. Follow-up task-363 (m-6, ui, @agent-complex, bug, medium): a lost WebGPU device leaves a dark page; linked from docs/web.md 7.7.
6. The long "For checks" line in docs/web.md section 7 rewrapped.

Review round 2 (2026-12-02): rewrapped the For checks bullet of docs/web.md section 7 (longest line now under 100 columns) and kept CreateSurfaceError::FailedToCreateSurfaceForAnyBackend on one line in web_renderer.rs's NO_RENDERER doc comment. Nothing else changed; cargo +nightly fmt --all --check clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Outcome: the guessed cause was wrong. The page already falls back to WebGL2: egui-wgpu 0.37 creates wgpu's instance with wgpu::util::new_instance_with_webgpu_detection, which drops WebGPU when requestAdapter() gives no adapter, and the build has wgpu's webgl feature. The blank page in the Android Emulator came from its default GPU mode (SwiftShader, forced on API 37), where Chrome composites no WebGL canvas. In -gpu host mode Chrome draws WebGL, and the supervisor saw main draw the panel there. Right after a cold start the GPU process can abort repeatedly. In two later boots this branch's page stayed dark on an unlost WebGL2 context; that is unexplained. The Android checks use -gpu host.

Changes:
- crates/orb-ui/src/web_renderer.rs (new, 3 unit tests): ?webgl asks wgpu for WebGL2 only. The start error text: no context or no adapter says the browser gives the page neither WebGPU nor WebGL2; any other error reads "the page could not start its renderer: ERROR".
- crates/orb-ui/src/web.rs: wgpu's adapter is logged at the start and is "renderer" in window.orbState().
- crates/orb-web/index.html: a lost WebGL context shows the error box with a Reload button instead of a dark page.
- docs/web.md section 7.7 records the renderer choice, the fallback, the error boxes and the emulator findings.
- Follow-up task-363: a lost WebGPU device leaves a dark page.

Criterion 1 is checked on the user's decision. On 2026-12-02 the supervisor offered "finish and merge task-360, which needs your yes on closing task-361 as not needed", and the user answered "go". It also rests on the user's WebGL demos in the host-GPU emulator, the supervisor's screenshot of main drawing there, and this branch keeping main's drawing path. I have no emulator screenshot of this branch drawing.

Evidence:
- Emulator, default mode: adapter Gl (SwiftShader). 39 frames were drawn with no WebGL error, and the song plays after a tap. No WebGL canvas is composited.
- Emulator: the start error box and the context-lost box both show.
- Brave via the extension: the default page is unchanged (BrowserWebGpu). ?webgl draws the same panel (138 of 3,371,760 color bytes differ by more than 16). A forced context loss shows the box.

Tests:
- cargo test --workspace 1357 passed, 0 failed, 8 ignored (round 1).
- After the review: cargo test -p orb-ui, clippy wasm32 orb-web and the nightly fmt check pass.

Branch worktree-agent-afbb52d6eb27f7efb, one commit. task-361 was closed as not needed.
<!-- SECTION:FINAL_SUMMARY:END -->
