//! The bundled desktop UI (milestone m-3): the song window of the original, drawn from the
//! SVG art set `assets/ui` with egui, with the original's widget behavior
//! (docs/ui_spec.md). `model` holds the state and the events the engine must hear; `link`
//! turns them into the original panel's messages and the real-time player's commands and
//! takes the player's snapshot back into the panel (task-045); `session` opens songs and the
//! built-in kit; `behavior` is the widgets' interaction math; `skin` is a look of the panel
//! (its layout and renderer; the modern one is `skin::svg::modern`, the classic one
//! `skin::classic`, drawn from the kit's bitmaps); `controller` runs all the
//! panel's input on the current skin's layout; `app` is the window.

pub mod about;
pub mod app;
pub mod art;
#[cfg(not(target_arch = "wasm32"))]
pub mod audio_window;
pub mod backdrop;
pub mod behavior;
pub mod big_editor;
pub mod browser;
pub mod clipboard;
pub mod collection;
pub mod controller;
pub mod crash;
pub mod djsong;
pub mod document;
pub mod drum_editor;
pub mod editor_frame;
pub mod embed;
pub mod error_box;
pub mod fx_view;
pub mod gen_history;
pub mod groove;
pub mod info;
pub mod key_help;
pub mod keys;
pub mod layout;
pub mod library;
pub mod link;
pub mod logo_anim;
pub mod menu;
pub mod midi_help;
pub mod midi_window;
pub mod mod_info;
pub mod model;
pub mod musickey;
pub mod palette;
pub mod pattern_editor;
pub mod pattern_json;
pub mod plugin_usage;
pub mod portable;
pub mod random303;
pub mod randomizer;
pub mod reborn;
pub mod remote;
pub mod routing_window;
pub mod row_menu;
pub mod section_leds;
pub mod session;
pub mod settings;
pub mod shortcuts;
pub mod skin;
pub mod stylegen;
pub mod template;
pub mod version;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod web_renderer;
