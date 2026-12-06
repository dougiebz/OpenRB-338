---
id: TASK-374
title: 'Web: fall back to WebGL2 when WebGPU fails at start, a compatibility button'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-04T11:10:00Z'
updated_date: '2026-12-04T12:40:00Z'
labels:
  - ui
milestone: m-6
dependencies: []
references:
  - docs/web.md
priority: high
type: bug
ordinal: 338700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: a user of the web app (2026-12-04) gets the renderer error box "Vulkan Error (format not supported) RGBA8Unorm" (the box of task-362/363, docs/web.md 7.7): their browser has a WebGPU adapter, but its Vulkan driver rejects a texture or surface format. Before the error box this was a blank page. Today the page falls back to WebGL2 only when WebGPU has no adapter (egui-wgpu's new_instance_with_webgpu_detection); a WebGPU that has an adapter but fails afterwards is not retried with WebGL2. `?webgl` (docs/web.md 7.7) forces wgpu's GL backend and is the manual workaround.

What (the user's request, 2026-12-04):
1. Automatic fallback: when WebGPU fails while the page starts (device creation, the surface configure, an uncaptured error or a lost device before or during the first frames, a short window after start to be chosen and documented), the page switches to WebGL2 by itself: it remembers the choice for this browser (localStorage, wrapped so a blocked storage does not break the page) and reloads with the GL backend, so the user gets a working page and later visits start with WebGL2. No reload loop: if WebGL2 also fails, the existing error boxes show, and a remembered choice is never retried endlessly.
2. A button in the renderer error box for errors after the start: "Try compatibility mode (WebGL)", which does the same (remember, reload with WebGL2).
3. A way back: `?webgpu` in the address clears the remembered choice (and `?webgl` keeps working as now). The About box or the debug info (docs/web.md 7.7, `gpuErrors`, the renderer name) shows which renderer is in use and whether it was chosen by the fallback.
4. If cheap, find which format/usage fails ("RGBA8Unorm": the canvas surface's format or a texture of egui-wgpu or ours, e.g. a storage or render-attachment usage the driver lacks) and whether asking for another format avoids it; record what is known in docs/web.md 7.7 with [C]/[G]. The fallback is the fix either way.

Check in Brave via the extension (the user's Brave; label it "Brave") and with the Android emulator if useful (docs/web.md 7.7 has the emulator notes: -gpu host). A WebGPU failure can be simulated with a debug switch like the existing `?debug-gpu-error` / `?debug-device-lost` (docs/web.md 7.7); use or extend those to test the fallback end to end.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A WebGPU failure during the start (simulated with a debug switch, and as far as reproducible, a real one) makes the page remember WebGL2 for this browser and reload drawing with WebGL2; no reload loop when WebGL2 fails too
- [x] #2 The renderer error box has a Try compatibility mode (WebGL) button that does the same
- [x] #3 ?webgpu clears the remembered choice; ?webgl works as before; the renderer in use and whether the fallback chose it are visible in the debug info
- [x] #4 docs/web.md 7.7 describes the fallback, the switches and what is known about the RGBA8Unorm error
- [x] #5 The user checks it
- [x] #6 cargo test --workspace, clippy (native and wasm32 orb-web/orb-worklet) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. web_renderer.rs (pure, tested natively): the renderer choice (auto / ?webgl / fallback) from the query and the remembered value; ?webgpu; the remembered value's text (localStorage key /OpenRB-338/renderer: 'webgl' and the reason); the reload URL with webgl=fallback added; ?debug-webgpu-fail[=error|lost|start]; the start window (until 10 s after the panel is first drawn whole).
2. web.rs start: read the choice (?webgpu clears the key); GL-only for ?webgl or the fallback; note the backend; on WebGPU, within the window, an uncaptured error, a lost device, a Lost surface status (on_surface_status wrapped) or eframe's start error (choice auto, navigator.gpu present) call use_webgl(reason): remember (wrapped storage), reload with webgl=fallback in the query (so a blocked or non-persistent storage cannot loop; a GL-only page never falls back). ?debug-gpu-error and ?debug-device-lost keep testing their boxes (no automatic fallback under them).
3. The renderer error box (uncaptured error, lost device) on WebGPU shows a 'Try compatibility mode (WebGL)' button (index.html, hidden by default) that calls use_webgl.
4. orbState: rendererChoice and fallbackReason; console line at start.
5. RGBA8Unorm: read egui-wgpu/eframe/wgpu sources for the formats used; docs/web.md 7.7 with [C]/[G].
6. Build, serve, check in Brave (simulated failure modes, ?webgpu, ?webgl, blocked storage via a stub, no loop); tests, clippy native+wasm, fmt.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a94fcc69fd0811a35 (based on next, 8681ce2).

Research (2026-12-04):
- egui-wgpu 0.37 drops WebGPU only without an adapter (setup.rs, new_instance_with_webgpu_detection). eframe 0.37 web_painter_wgpu.rs: a failure of the instance, the surface or RenderState::create is eframe's start error; the canvas is configured with render_state.target_format and view_formats [the same].
- wgpu 30.0.1 src/backend/webgpu.rs WebSurface::get_capabilities: [Rgba8Unorm, Bgra8Unorm (+Rgba16Float where configurable)], the preferred canvas format first. A configure() that throws is only logged; get_current_texture then reports SurfaceStatus::Lost (no uncaptured error). egui-wgpu preferred_framebuffer_format: the first Rgba8Unorm or Bgra8Unorm. egui textures: Rgba8Unorm, TEXTURE_BINDING|COPY_DST (renderer.rs about line 729).
- The spelling RGBA8Unorm is Dawn's (TextureFormat::RGBA8Unorm), not wgpu's Debug (Rgba8Unorm): the user's error is Chrome/Dawn's, from its Vulkan backend [G]. Web search: on Android canvases go through an AHardwareBuffer, which has RGBA8 and no BGRA8 (Vulkanised 2024 talk by Brandon Jones), so Bgra8Unorm is no way out [G]. Recorded in docs/web.md 7.7.

Implementation:
- web_renderer.rs: Choice (auto/webgl/fallback), choice(query, remembered), webgpu_param, remembered_text/remembered_reason (key /OpenRB-338/renderer), fallback_url (adds webgl=fallback, drops webgl/webgpu/debug-webgpu-fail), DebugFail and debug_fail_param, START_WINDOW_MS (10 s after the panel is first drawn whole) and in_start_window, switching_text; native tests.
- web.rs: CHOICE, WEBGPU, AUTO_FALLBACK, FALLING_BACK, SURFACE_LOST; use_webgl (storage wrapped, location.replace(fallback_url)); renderer_failure from uncaptured_error, device_lost, surface_status (3 Lost statuses; on_surface_status wrapped) and eframe's start error (choice auto, navigator.gpu present); show_renderer_box shows the button on WebGPU; orbState rendererChoice and fallbackReason; ?debug-webgpu-fail=error|lost|start; ?debug-gpu-error and ?debug-device-lost turn the automatic fallback off (their boxes stay testable). index.html: the hidden #orb-error-webgl button.
- No loop by construction: the reload's query has webgl=fallback, so the new page is GL-only whatever the storage kept, and a GL-only page never falls back.

Brave checks (via the extension, port 8374, all as expected; details in docs/web.md 7.7): ?webgpu auto; ?debug-webgpu-fail (error), =lost and =start each loaded the page once more as ?webgl=fallback with Gl Other Brave and the reason; the plain address then started with GL from the key; remembered + ?debug-gpu-error: its box without the button, no reload; ?webgpu&debug-gpu-error and ?webgpu&debug-device-lost: their boxes with the button, which loaded the page with GL; blocked localStorage (a copy of index.html whose localStorage getter throws SecurityError) + ?debug-webgpu-fail: one reload, GL, panel drawn; ?webgl: rendererChoice webgl; ?webgpu cleared the key. Not seen: a real WebGPU failure, a Lost surface. Android emulator not used.

User check (2026-12-04): the user checked the fallback on the served build of f6e7d95 and said "fallback good" (relayed by the supervisor).

Review round 1 (2026-12-04, send back; the supervisor rebased the branch onto main 861ca8e, the commit was 55b30f4):
1. The start-error fallback was gated on navigator.gpu existing, not on WebGPU being the renderer: with navigator.gpu but no WebGPU adapter egui-wgpu starts on GL, and a GL start failure would have "fallen back" with a WebGPU reason. Fixed: the device descriptor callback notes the adapter's backend (WEBGPU), and web_renderer::start_falls_back(webgl_only, webgpu_adapter, auto) decides (unit test only_a_webgpu_adapters_start_error_falls_back). docs/web.md 7.7 "No renderer at all" now says that such a page shows the start error box, with no reload; "What counts" updated.
2. fallbackReason: the code gave "" for an unknown reason, and the doc said null. Now null (choice_state), and the doc says when.
3. docs/web.md 7.7: "On Android the preferred format is rgba8unorm" and "Asking another format is not a fix" are now tagged [G], with their source (web search: Brandon Jones, Google, Vulkanised 2024).

Round 1 checks: fmt, clippy native and wasm32 clean; cargo test --workspace 1399 passed, 0 failed (one new test); dist/web rebuilt. Brave via the extension (port 8375, since 8374 was taken by another server): ?webgpu&debug-webgpu-fail=start still falls back (Gl Other Brave, the requestDevice reason); ?webgl=fallback with the key removed gives fallbackReason null. A GL start failure on a browser with navigator.gpu but no WebGPU adapter cannot be produced here; it is covered by the unit test.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The web page now switches to WebGL2 by itself when WebGPU fails while it starts, and the renderer error box has a Try compatibility mode (WebGL) button for failures after that (branch worktree-agent-a94fcc69fd0811a35, one commit on main 861ca8e after the supervisor's rebase; review round 1 fixed).

- Triggers (only while the renderer is WebGPU): eframe's start error (choice auto, and wgpu chose a WebGPU adapter), a wgpu error no error scope caught, a lost device, or three Lost surface statuses, all within the start window: from the start until 10 s after the panel is first drawn whole. After the window the error box shows the button.
- The switch: the choice is remembered in localStorage (/OpenRB-338/renderer; a blocked storage only logs), and the page loads its address again with webgl=fallback added. The reloaded page is GL-only whatever the storage kept, and a GL-only page never falls back, so it cannot loop. If WebGL2 fails too, the existing error boxes show.
- ?webgpu clears the remembered choice and ?webgl works as before. orbState shows rendererChoice (auto/webgl/fallback) and fallbackReason, and the console logs the renderer choice.
- ?debug-webgpu-fail[=error|lost|start] simulates the failure on WebGPU only. ?debug-gpu-error and ?debug-device-lost turn the automatic fallback off, so their boxes (now with the button) stay testable.
- RGBA8Unorm: the spelling is Dawn's, so this is Chrome's Vulkan backend on the user's device [G]. The canvas is Rgba8Unorm or Bgra8Unorm and egui's textures are Rgba8Unorm with TEXTURE_BINDING|COPY_DST [C]. Another format is no way out: on Android the canvas has only RGBA8 [G]. All of this is in docs/web.md 7.7.
- Tests: cargo test --workspace 1398 passed, 0 failed (including 6 new web_renderer tests). Clippy native and wasm32 (orb-web, orb-worklet) and nightly fmt are clean. Checked in Brave via the extension: all three simulated failures, the button, a remembered choice, WebGL2 failing too, blocked storage, ?webgl and ?webgpu. A real WebGPU failure was not seen. The user checked the fallback on the served build of f6e7d95 on 2026-12-04 ("fallback good"; AC 5).
<!-- SECTION:FINAL_SUMMARY:END -->
