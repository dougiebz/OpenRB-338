---
id: TASK-363
title: 'Web: a lost WebGPU device leaves a dark page'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-02T17:21:00Z'
updated_date: '2026-12-03T06:57:00Z'
labels:
  - ui
milestone: m-6
dependencies: []
references:
  - docs/web.md
  - crates/orb-ui/src/web.rs
  - crates/orb-web/index.html
priority: medium
type: bug
ordinal: 330700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the web page (crates/orb-ui/src/web.rs, crates/orb-web/index.html) draws with eframe 0.37 on wgpu 30, WebGPU where the browser has an adapter, else WebGL2 (docs/web.md section 7.7, task-360). task-360 made a lost WebGL context show the page's error box (index.html listens for webglcontextlost on #orb-canvas), because neither wgpu's GL backend nor eframe recovers one and the canvas stays empty. A lost WebGPU device (GPUDevice.lost resolves: a GPU process crash, a driver reset, the browser reclaiming the device) is not handled: egui-wgpu owns the device (eframe's WebPainterWgpu, RenderState), nothing in eframe 0.37 or egui-wgpu 0.37 reacts to the loss, and the page is left dark with no message.

What to do:
- Find how the page can learn of the loss: the wgpu device's lost callback (wgpu::Device::set_device_lost_callback on the RenderState's device, reachable from eframe's CreationContext.wgpu_render_state) or GPUDevice.lost on the web, and whether eframe 0.37 exposes what is needed.
- On a lost device, show the page's error box (web.rs show_error_box or index.html's showError) with a message like the context-lost one ("The browser lost the page's graphics ... Reload the page to start again."), and remove the loading screen if it is up. A device destroyed by the page itself on unload must not show the box.
- Check it in Brave on the Mac (WebGPU): force a loss (e.g. device.destroy() from the console through a test hook, or chrome://gpucrash) and see the box; and check that the normal page is unchanged.
- Record the result in docs/web.md section 7.7.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A lost WebGPU device shows the page's error box with a message and a Reload button, not a dark page
- [x] #2 Leaving or reloading the page shows no box
- [x] #3 Checked in Brave on the Mac with a forced device loss; the normal page is unchanged
- [x] #4 docs/web.md section 7.7 records how the loss is detected
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Detect the loss with wgpu's Device::set_device_lost_callback on the RenderState's device (cc.wgpu_render_state in web.rs start). On WebGPU (wgpu 30.0.1 src/backend/webgpu.rs:2622) it is a then() on GPUDevice.lost, so it fires on any loss. Register it only on the BrowserWebGpu backend: the WebGL path keeps its own webglcontextlost handler in index.html, unchanged.
2. The callback (web::device_lost): logs the reason and message, removes the loading screen and shows the error box once, with web_renderer::device_lost's text (the context-lost wording, plus the browser's message). After a loss, an uncaptured wgpu error does not replace the box.
3. Unload: the page never calls GPUDevice.destroy() (WebDevice's Drop is a no-op, eframe's destroy only drops the RenderState), and a pagehide sets a flag that suppresses the box (cleared on pageshow), so leaving or reloading shows nothing.
4. ?debug-device-lost: calls device.destroy() after the start, the handler's test (inert unless given; a Destroyed reason shows the box only under this switch).
5. Unit test for the text in web_renderer; fmt, clippy native and wasm32, cargo test --workspace.
6. Check in Brave via the extension: default page unchanged, ?debug-device-lost shows the box once, ?webgl with loseContext unchanged, reload shows no box. Record in docs/web.md 7.7.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a978e24368f40c7b9

Research (wgpu 30.0.1 as locked, egui-wgpu 0.37.0, eframe 0.37.0 sources in ~/.cargo/registry):
- wgpu::Device::set_device_lost_callback (src/api/device.rs:681). On WebGPU (src/backend/webgpu.rs:2622) it is a Closure::once on GPUDevice.lost().then(...), reason mapped to Destroyed or Unknown, message = GPUDeviceLostInfo.message. On wgpu-core (GL) the closure goes to wgpu-core's device (device/resource.rs:987, 5424).
- egui-wgpu 0.37 and eframe 0.37 set no lost callback; eframe's WebPainterWgpu::destroy (web_painter_wgpu.rs:393) only drops the RenderState, and wgpu's WebDevice Drop is a no-op (webgpu.rs:2716): the page never calls GPUDevice.destroy() itself.
- Decision inside the task: the callback is set only when the adapter backend is BrowserWebGpu, so the WebGL2 path stays index.html's webglcontextlost handler (no double box).

Code: crates/orb-ui/src/web.rs device_lost (the callback: log, remove loading screen, box once; Destroyed only under ?debug-device-lost; nothing between pagehide and pageshow), listen_pagehide, DEVICE_LOST / PAGE_HIDDEN / DEBUG_DESTROYED thread-locals, deviceLost in orbState, ?debug-device-lost (device.destroy() 3 s after the device is made); uncaptured_error no longer replaces the lost box. crates/orb-ui/src/web_renderer.rs device_lost text + unit test.

Checks, Brave via the extension (reports Chrome 157), macOS, served by scripts/build-web.sh --serve 8473 on 127.0.0.1 (stopped afterwards):
- ?debug-device-lost: console "?debug-device-lost: destroying the device" then "the WebGPU device was lost (Destroyed): Device was destroyed."; one box with the text plus "Device was destroyed.", Reload button; deviceLost true, gpuErrors 0, loading screen gone. Screenshot /var/folders/d3/j3y1khms3fjf3dj88h_y56y00000gn/T/claude-chrome-screenshots-juNTzN/screenshot-1796280369728-5.jpg
- Reload button reloaded the page. With a synthetic pagehide dispatched before the destroy: loss logged, no box (deviceLost false, error box class empty).
- Reload of the default page and leaving it for ?webgl: no lost line at all in the console (kept across navigations): Brave does not resolve lost on unload.
- Default page: BrowserWebGpu, limit 8192, largest 8192x32, canvas 2518x1784, gpuErrors 0, no box. Screenshot /var/folders/d3/j3y1khms3fjf3dj88h_y56y00000gn/T/claude-chrome-screenshots-juNTzN/screenshot-1796280405503-6.jpg
- ?webgl (Gl Other Brave) + WEBGL_lose_context.loseContext(): the context-lost box as before (no message line), deviceLost false. Screenshot /var/folders/d3/j3y1khms3fjf3dj88h_y56y00000gn/T/claude-chrome-screenshots-juNTzN/screenshot-1796280428388-7.jpg
- Not done: a real GPU process crash (brave://gpucrash restarts the GPU process of the user's whole browser), so the Unknown reason is not seen.
- Native app and plugin: web.rs is cfg(target_arch = "wasm32") only; web_renderer gains a plain function. No native code path changes.

Review round 1 (send back): the ?debug-device-lost comment in web.rs said the device is destroyed once the panel is drawn; it is a fixed 3 s timer set with the callback, and the comment now says so. The /var/folders/... screenshot paths in the notes above are temporary (the extension's scratch folder) and are not kept.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A lost WebGPU device now shows the page's error box instead of a dark page. Branch worktree-agent-a978e24368f40c7b9, one commit on dce1783.

How: crates/orb-ui/src/web.rs sets wgpu's Device::set_device_lost_callback on the device eframe made (CreationContext.wgpu_render_state), only on the BrowserWebGpu backend; wgpu 30.0.1 implements it on the web as a then() on GPUDevice.lost. The callback (web::device_lost) logs the reason and message, removes the loading screen and shows the box once with the context-lost wording plus the browser's message (web_renderer::device_lost). The page never destroys its device itself; a Destroyed reason shows the box only under the new ?debug-device-lost switch (device.destroy() 3 s after the start, inert unless given), and between pagehide and pageshow no loss shows a box. An uncaptured wgpu error after the loss does not replace the box; orbState() has deviceLost. WebGL2 keeps index.html's webglcontextlost handler, unchanged. docs/web.md 7.7 records the detection and the checks.

Checked in Brave via the extension (Chrome 157, macOS): ?debug-device-lost shows one box with "Device was destroyed." and Reload (which reloads); a synthetic pagehide before the loss suppresses it; reloading or leaving the default page logs no loss and shows no box; the default page draws as before; ?webgl + loseContext shows the context-lost box as before. Not checked: a real GPU process crash (Unknown reason).

Tests: cargo test --workspace 1363 passed, 0 failed; clippy native --all-targets and wasm32 -p orb-web clean; nightly fmt clean. web.rs is wasm32-only, so the native app and the plugin are unchanged.
<!-- SECTION:FINAL_SUMMARY:END -->
