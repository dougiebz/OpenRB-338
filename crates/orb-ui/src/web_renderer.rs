//! The web page's renderer (task-360, task-362, `docs/web.md` section 7.7): the query that
//! forces WebGL2, the start error's text, the texture limit the page asks the device for, the
//! canvas's largest CSS size under it, the text of a wgpu error and of a lost WebGPU device
//! (task-363). Plain functions, tested natively; `web.rs` uses them.
//!
//! eframe draws the page with wgpu. egui-wgpu asks for WebGPU and WebGL2 and drops WebGPU when
//! `navigator.gpu.requestAdapter()` gives no adapter
//! (`wgpu::util::new_instance_with_webgpu_detection`), so a browser with `navigator.gpu` but no
//! adapter draws with WebGL2 by itself.

/// Whether `query` (`?skin=modern&webgl`, with or without the `?`) has the parameter `webgl`:
/// the page asks wgpu for its GL backend only (WebGL2), for the checks on a browser that has
/// WebGPU.
pub fn webgl_param(query: &str) -> bool {
    query
        .trim_start_matches('?')
        .split('&')
        .any(|p| p == "webgl" || p.starts_with("webgl="))
}

/// The texts of wgpu's errors for a browser that gives the page no renderer: no WebGPU or
/// WebGL2 context for the canvas (wgpu-core's
/// `CreateSurfaceError::FailedToCreateSurfaceForAnyBackend`) or no adapter (wgpu-types'
/// `RequestAdapterError::NotFound`).
const NO_RENDERER: [&str; 2] = [
    "Failed to create surface for any enabled backend",
    "No suitable graphics adapter found",
];

/// The text of the page's error box when eframe could not start (`error` is eframe's). Without
/// a renderer it says the browser gives the page neither WebGPU nor WebGL2; any other error is
/// shown as the renderer's start failure.
pub fn start_error(error: &str) -> String {
    if NO_RENDERER.iter().any(|t| error.contains(t)) {
        format!(
            "this browser cannot draw the panel: it gives the page neither WebGPU nor WebGL2 \
             (is hardware acceleration off?).\n\n{error}"
        )
    } else {
        format!("the page could not start its renderer: {error}")
    }
}

/// The largest texture side egui-wgpu 0.37 asks every device for
/// (`WgpuSetupCreateNew::without_display_handle`, src/setup.rs: 8192, for 4k+ displays). An
/// adapter that has less would fail `request_device` with it.
pub const EGUI_TEXTURE_LIMIT: u32 = 8192;

/// The value of the query's `max-texture=N` (for the checks: a lower texture limit than the
/// adapter's), when it is a whole number of at least 64.
pub fn max_texture_param(query: &str) -> Option<u32> {
    query
        .trim_start_matches('?')
        .split('&')
        .find_map(|p| p.strip_prefix("max-texture="))
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&n| n >= 64)
}

/// The largest texture side the page asks the device for: egui-wgpu's 8192, but no more than
/// the adapter's `max_texture_dimension_2d` (so a GPU with 4096 starts instead of failing), and
/// no more than the query's `max-texture=N`.
pub fn texture_limit(adapter: u32, query: &str) -> u32 {
    let limit = EGUI_TEXTURE_LIMIT.min(adapter);
    max_texture_param(query).map_or(limit, |n| limit.min(n))
}

/// The canvas's largest CSS size (both sides, in CSS pixels) at `dpr` device pixels per CSS
/// pixel, so that its drawing buffer, the surface texture eframe sizes to the CSS size times
/// the DPR, stays within `limit` (one pixel to spare for the browser's rounding).
pub fn canvas_max_css(limit: u32, dpr: f64) -> f64 {
    let dpr = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    };
    ((f64::from(limit) - 1.0) / dpr).floor().max(1.0)
}

/// The larger of two texture sizes (width, height): by the longer side, then by the area.
pub fn larger(a: [u32; 2], b: [u32; 2]) -> [u32; 2] {
    let key = |s: [u32; 2]| (s[0].max(s[1]), u64::from(s[0]) * u64::from(s[1]));
    if key(b) > key(a) { b } else { a }
}

/// The text of the page's error box for a wgpu error no error scope caught (the device's
/// uncaptured error handler): the panel may not be drawn after it.
pub fn uncaptured_error(error: &str) -> String {
    format!(
        "The panel's renderer reported an error, so the panel may not be drawn. The browser's \
         console has the details.\n\n{}\n\nReload the page to start again.",
        error.trim_end()
    )
}

/// The text of the page's error box for a lost WebGPU device (task-363; the device's lost
/// callback, `web::device_lost`): the context-lost box's words (index.html), and the browser's
/// message under them when it gave one.
pub fn device_lost(message: &str) -> String {
    let text = "The browser lost the page's graphics (its GPU process stopped or was reset), so \
                the panel cannot be drawn. Reload the page to start again.";
    match message.trim() {
        "" => text.to_string(),
        m => format!("{text}\n\n{m}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webgl_is_a_parameter_of_its_own() {
        assert!(webgl_param("?webgl"));
        assert!(webgl_param("?skin=modern&webgl"));
        assert!(webgl_param("webgl=1"));
        assert!(!webgl_param(""));
        assert!(!webgl_param("?skin=webgl"));
        assert!(!webgl_param("?webgl2"));
    }

    #[test]
    fn no_surface_or_no_adapter_says_the_browser_cannot_draw() {
        for e in [
            "failed to create wgpu surface: Failed to create surface for any enabled backend: \
             {Gl: InstanceError { message: \"canvas.getContext() returned null\" }}",
            "No suitable graphics adapter found; noop not explicitly enabled",
        ] {
            let t = start_error(e);
            assert!(t.starts_with("this browser cannot draw the panel: "), "{t}");
            assert!(t.ends_with(e), "{t}");
        }
    }

    #[test]
    fn another_error_is_the_renderer_start_failure() {
        let e = "wgpu error: Parent device is lost";
        assert_eq!(
            start_error(e),
            format!("the page could not start its renderer: {e}")
        );
    }

    #[test]
    fn the_texture_limit_is_eguis_unless_the_adapter_or_the_query_has_less() {
        assert_eq!(texture_limit(16384, ""), 8192);
        assert_eq!(texture_limit(8192, "?webgl"), 8192);
        assert_eq!(texture_limit(4096, ""), 4096);
        assert_eq!(texture_limit(16384, "?webgl&max-texture=2048"), 2048);
        assert_eq!(texture_limit(4096, "?max-texture=6000"), 4096);
        // not a number, or too small: ignored
        assert_eq!(texture_limit(16384, "?max-texture=big"), 8192);
        assert_eq!(texture_limit(16384, "?max-texture=8"), 8192);
        assert_eq!(max_texture_param("max-texture=1000"), Some(1000));
        assert_eq!(max_texture_param("?xmax-texture=1000"), None);
    }

    #[test]
    fn the_canvas_buffer_stays_within_the_limit() {
        for (limit, dpr) in [
            (8192, 1.0),
            (8192, 2.625),
            (4096, 3.5),
            (2048, 2.0),
            (2048, 1.25),
        ] {
            let css = canvas_max_css(limit, dpr);
            // eframe's buffer is the CSS size times the DPR, rounded
            assert!(
                (css * dpr).round() < f64::from(limit),
                "{limit} {dpr} {css}"
            );
            assert!(
                ((css + 1.0) * dpr).round() >= f64::from(limit) - 1.0,
                "{limit} {dpr}"
            );
        }
        assert_eq!(canvas_max_css(2048, 2.0), 1023.0);
        assert_eq!(canvas_max_css(2048, 0.0), 2047.0);
        assert_eq!(canvas_max_css(2048, f64::NAN), 2047.0);
    }

    #[test]
    fn the_larger_texture_has_the_longer_side() {
        assert_eq!(larger([0, 0], [10, 20]), [10, 20]);
        assert_eq!(larger([4000, 10], [3000, 3000]), [4000, 10]);
        assert_eq!(larger([3000, 2000], [2000, 3000]), [3000, 2000]);
        assert_eq!(larger([3000, 2000], [3000, 2500]), [3000, 2500]);
    }

    #[test]
    fn an_uncaptured_error_names_the_renderer_and_keeps_the_text() {
        let e = "Validation Error\n\nCaused by:\n  In Device::create_texture\n";
        let t = uncaptured_error(e);
        assert!(
            t.starts_with("The panel's renderer reported an error"),
            "{t}"
        );
        assert!(
            t.contains("Caused by:\n  In Device::create_texture\n\nReload"),
            "{t}"
        );
    }

    #[test]
    fn a_lost_device_says_so_and_keeps_the_browsers_message() {
        let t = device_lost("");
        assert!(t.starts_with("The browser lost the page's graphics"), "{t}");
        assert!(t.ends_with("Reload the page to start again."), "{t}");
        assert_eq!(device_lost(" \n"), t);
        assert_eq!(
            device_lost("Device was destroyed."),
            format!("{t}\n\nDevice was destroyed.")
        );
    }
}
