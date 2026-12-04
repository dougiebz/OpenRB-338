//! The computer keyboard (docs/ui_spec.md section 10, mapping decided in task-054): keys by
//! their physical US position as the manual pictures them, whatever the layout. The window
//! gives each key press as an egui key; this module maps it to what the panel does.
//!
//! egui 0.37 cannot tell a numpad key from the key it shares a name with (egui-winit maps
//! `Numpad4` and `Digit4` both to `Key::Num4`, `NumpadEnter` to `Enter`, `NumpadSubtract` to
//! `Minus`, `NumpadDivide` to `Slash`; `NumpadMultiply` gives no key at all). So the keys the
//! original keeps apart on its own codes are resolved by the mode and the focus, see [`map`].

use egui::Key;

/// The Options menu's keyboard mode (docs/ui_spec.md section 10): one setting, two values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyMode {
    /// "Program Synth from Keyboard" (Ctrl/Cmd+F): the focused row's synth and tap keys.
    #[default]
    Synth,
    /// "Select Patterns from Keyboard" (Ctrl/Cmd+G): the four rows' pattern buttons.
    Patterns,
}

/// What a key does to the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The same as a mouse down on the trigger, toggle or grid button of this layout id.
    Press(String),
    /// A repeat or wind button (tempo, bar, rewind, fast forward): a step at the key press, then
    /// the held-button schedule. The layout id of the arrow.
    Arrow(&'static str),
    /// Space: Play if stopped, Stop otherwise.
    PlayStop,
    /// Numpad 1 / 2: locate to the loop start (false) or the loop end (true).
    Locate(bool),
    /// Up / Down: the focus moves by -1 / +1 row, wrapping.
    Focus(i32),
    /// Tab (false) / Shift+Tab (true) on a 303: the playing step becomes a note / a rest.
    Tap303(bool),
    /// A drum tap key: instrument 0 (AC) to 11 of the focused drum machine.
    TapDrum(usize),
    /// This fork's solo: mixer channel 0..=3 alone; again, every channel on.
    Solo(usize),
}

/// The 303 pitch keys, `C F V G B N J M K , L . /` = notes 0..=12.
const PITCH: [Key; 13] = [
    Key::C,
    Key::F,
    Key::V,
    Key::G,
    Key::B,
    Key::N,
    Key::J,
    Key::M,
    Key::K,
    Key::Comma,
    Key::L,
    Key::Period,
    Key::Slash,
];

/// The drum tap keys, `A S D F G H J K L ; '` = instruments 1..=11.
const DRUM: [Key; 11] = [
    Key::A,
    Key::S,
    Key::D,
    Key::F,
    Key::G,
    Key::H,
    Key::J,
    Key::K,
    Key::L,
    Key::Semicolon,
    Key::Quote,
];

/// The pattern keys of the four rows: `1`..`8`, `Q`..`I`, `A`..`K`, `Z`..`,`.
const PATTERN: [[Key; 8]; 4] = [
    [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
    ],
    [
        Key::Q,
        Key::W,
        Key::E,
        Key::R,
        Key::T,
        Key::Y,
        Key::U,
        Key::I,
    ],
    [
        Key::A,
        Key::S,
        Key::D,
        Key::F,
        Key::G,
        Key::H,
        Key::J,
        Key::K,
    ],
    [
        Key::Z,
        Key::X,
        Key::C,
        Key::V,
        Key::B,
        Key::N,
        Key::M,
        Key::Comma,
    ],
];

/// This fork's mixer channel of a digit key: `1`..`4` = channel 0..=3 (303-1, 303-2, 808, 909).
pub fn channel_key(k: Key) -> Option<usize> {
    [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
        .iter()
        .position(|&d| d == k)
}

/// This fork's effect switch of a digit key: `5`..`8` = the Delay, the Distortion, the PCF and
/// the Compressor.
pub fn effect_key(k: Key) -> Option<&'static str> {
    Some(match k {
        Key::Num5 => "delay.on",
        Key::Num6 => "dist.on",
        Key::Num7 => "pcf.on",
        Key::Num8 => "comp.on",
        _ => return None,
    })
}

/// This fork's function keys, in both modes: F1..F4 mute and unmute the mixer channels, F5..F8
/// switch the four effects (the live keys of Select Patterns mode, whose digits select patterns).
pub fn function_key(k: Key) -> Option<String> {
    let fs = [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
    ];
    let i = fs.iter().position(|&f| f == k)?;
    Some(if i < 4 {
        format!("mixer{}.mute", i + 1)
    } else {
        effect_key([Key::Num5, Key::Num6, Key::Num7, Key::Num8][i - 4])?.into()
    })
}

/// The key an event stands for: its physical position, else (a platform that does not report
/// it, or a scancode egui does not know) the logical key, which then follows the layout.
pub fn position(key: Key, physical: Option<Key>) -> Key {
    physical.unwrap_or(key)
}

/// What the key `k` (a [`position`]) does with `shift` held, in `mode`, with the focus on row
/// `focus` (0..=3: the two 303s, the 808, the 909). `None`: the key does nothing.
///
/// A key the original keeps on two codes (the numpad's and the main keyboard's) is resolved:
/// - digits `1`..`8` select patterns in [`KeyMode::Patterns`] (and then `4 5 7 8 1 2` are no
///   transport keys); in [`KeyMode::Synth`] all digits are the numpad's;
/// - Enter is the 303's Step when a 303 has the focus in Synth mode, else Play;
/// - `/` is the 303's high C there, else the loop switch;
/// - `-` is Note/Pause (303) or AC (drums) in Synth mode, else tempo down.
///
/// `=` is the alias of Note/Pause and AC (the main keyboard's OEM plus key), only in Synth mode.
pub fn map(k: Key, shift: bool, mode: KeyMode, focus: usize) -> Option<Action> {
    let synth = mode == KeyMode::Synth;
    let is303 = focus < 2;
    let press = |id: &str| Some(Action::Press(id.into()));
    // This fork's live keys (Doug 2026-12-04: "the shift should maybe be solo, but 1-4 there
    // should be toggle mute"), in both modes: Shift+1..4 solo a mixer channel (303-1, 303-2,
    // 808, 909), Shift+5..8 turn the Delay, the Distortion, the PCF and the Compressor on and
    // off; F1..F4 mute, F5..F8 the effects. In Program Synth mode 1..4 alone mute (below).
    if shift && let Some(c) = channel_key(k) {
        return Some(Action::Solo(c));
    }
    if shift && let Some(id) = effect_key(k) {
        return press(id);
    }
    if let Some(id) = function_key(k) {
        return press(&id);
    }
    // Always active (the window's handler).
    match k {
        Key::Space => return Some(Action::PlayStop),
        Key::ArrowUp => return Some(Action::Focus(-1)),
        Key::ArrowDown => return Some(Action::Focus(1)),
        // this fork's: the wind and the loop's ends, on keys of their own since 1, 2 and 4 mute
        Key::ArrowLeft => return Some(Action::Arrow("transport.rewind")),
        Key::ArrowRight => return Some(Action::Arrow("transport.ff")),
        Key::Home => return Some(Action::Locate(false)),
        Key::End => return Some(Action::Locate(true)),
        Key::Insert => return press("transport.record"),
        // numpad + ; a shifted `=` (`+` on a US keyboard) is no alias of Note/Pause/AC
        Key::Plus => return Some(Action::Arrow("transport.tempo_up")),
        Key::Equals if shift => return Some(Action::Arrow("transport.tempo_up")),
        _ => {}
    }
    if synth {
        // The focused row's synth keys.
        let row = format!("tb303_{}", focus + 1);
        if is303 {
            if let Some(n) = PITCH.iter().position(|&p| p == k) {
                return press(&format!("{row}.key{n}"));
            }
            let name = match k {
                Key::Enter => "step",
                Key::Backspace => "back",
                Key::P => "accent",
                Key::OpenBracket => "slide",
                Key::Semicolon => "down",
                Key::Quote => "up",
                Key::Minus | Key::Equals => "note_pause",
                Key::Tab => return Some(Action::Tap303(shift)),
                _ => "",
            };
            if !name.is_empty() {
                return press(&format!("{row}.{name}"));
            }
        } else {
            if matches!(k, Key::Minus | Key::Equals) {
                return Some(Action::TapDrum(0));
            }
            if let Some(n) = DRUM.iter().position(|&p| p == k) {
                return Some(Action::TapDrum(n + 1));
            }
        }
    } else if let Some((r, b)) = PATTERN
        .iter()
        .enumerate()
        .find_map(|(r, row)| row.iter().position(|&p| p == k).map(|b| (r, b)))
    {
        return press(&format!("pattern{}.pattern{}", r + 1, b + 1));
    }
    // This fork's: in Program Synth mode 1..4 mute and unmute the mixer channels (they were the
    // numpad's Locate and Rewind, now Home, End and Left).
    if synth && let Some(c) = channel_key(k) {
        return press(&format!("mixer{}.mute", c + 1));
    }
    // The numpad's transport keys.
    match k {
        Key::Enter => press("transport.play"),
        Key::Num0 => press("transport.stop"),
        Key::Slash => press("transport.loop"),
        Key::Minus => Some(Action::Arrow("transport.tempo_down")),
        Key::Num7 if synth => Some(Action::Arrow("transport.bar_down")),
        Key::Num8 if synth => Some(Action::Arrow("transport.bar_up")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_live_keys_solo_mute_and_switch_the_effects() {
        let p = |id: &str| Some(Action::Press(id.into()));
        for mode in [KeyMode::Synth, KeyMode::Patterns] {
            for focus in 0..4 {
                assert_eq!(map(Key::Num1, true, mode, focus), Some(Action::Solo(0)));
                assert_eq!(map(Key::Num4, true, mode, focus), Some(Action::Solo(3)));
                assert_eq!(map(Key::Num5, true, mode, focus), p("delay.on"));
                assert_eq!(map(Key::Num8, true, mode, focus), p("comp.on"));
                assert_eq!(map(Key::F2, false, mode, focus), p("mixer2.mute"));
                assert_eq!(map(Key::F7, false, mode, focus), p("pcf.on"));
                assert_eq!(
                    map(Key::Home, false, mode, focus),
                    Some(Action::Locate(false))
                );
                assert_eq!(
                    map(Key::ArrowLeft, false, mode, focus),
                    Some(Action::Arrow("transport.rewind"))
                );
            }
        }
        // unshifted: mute in Program Synth mode, the patterns in Select Patterns mode
        assert_eq!(map(Key::Num1, false, KeyMode::Synth, 0), p("mixer1.mute"));
        assert_eq!(map(Key::Num3, false, KeyMode::Synth, 2), p("mixer3.mute"));
        assert_eq!(
            map(Key::Num1, false, KeyMode::Patterns, 0),
            Some(Action::Press("pattern1.pattern1".into()))
        );
    }

    #[test]
    fn missing_physical_key_falls_back_to_the_logical_one() {
        assert_eq!(position(Key::A, None), Key::A);
        assert_eq!(position(Key::Q, Some(Key::A)), Key::A);
    }

    #[test]
    fn minus_and_equals_are_note_pause_or_ac() {
        for k in [Key::Minus, Key::Equals] {
            assert_eq!(
                map(k, false, KeyMode::Synth, 1),
                Some(Action::Press("tb303_2.note_pause".into()))
            );
            assert_eq!(map(k, false, KeyMode::Synth, 3), Some(Action::TapDrum(0)));
        }
        assert_eq!(
            map(Key::Minus, false, KeyMode::Patterns, 0),
            Some(Action::Arrow("transport.tempo_down"))
        );
        assert_eq!(map(Key::Equals, false, KeyMode::Patterns, 0), None);
    }

    #[test]
    fn patterns_mode_digits_select_and_synth_mode_digits_are_the_numpad() {
        assert_eq!(
            map(Key::Num5, false, KeyMode::Patterns, 3),
            Some(Action::Press("pattern1.pattern5".into()))
        );
        assert_eq!(
            map(Key::Comma, false, KeyMode::Patterns, 0),
            Some(Action::Press("pattern4.pattern8".into()))
        );
        // this fork's: 1..4 mute there; 5 (the numpad's fast forward) is Right now
        assert_eq!(map(Key::Num5, false, KeyMode::Synth, 0), None);
        assert_eq!(
            map(Key::Num8, false, KeyMode::Synth, 0),
            Some(Action::Arrow("transport.bar_up"))
        );
    }
}
