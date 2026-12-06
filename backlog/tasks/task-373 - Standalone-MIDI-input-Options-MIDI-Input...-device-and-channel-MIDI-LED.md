---
id: TASK-373
title: 'Standalone MIDI input: Options > MIDI Input..., device and channel, MIDI LED'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-04T11:03:00Z'
updated_date: '2026-12-04T13:16:00Z'
labels:
  - ui
  - player
milestone: m-7
dependencies: []
references:
  - docs/midi.md
  - docs/standard_midi_mapping.md
  - docs/ui_spec.md
priority: medium
type: feature
ordinal: 337700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the first increment of MIDI input in the standalone app (OpenRB-338), split from task-188 by the user on 2026-12-04. task-194 was decided A: notes keep their ReBirth meaning (the Standard Mapping, task-182, docs/midi.md 3, docs/standard_midi_mapping.md); nothing plays live. The plugin already feeds the Standard Mapping layer from the host; this task feeds it from a MIDI port in the standalone app. Quick Mapping, recording MIDI moves and the rest stay in task-188; MIDI clock is task-184.

The user's design (2026-12-04):
- Options > MIDI Input... opens a window (standalone app only; the plugin's MIDI is the host's, so its Options menu has no such item; the web app: only if the browser's Web MIDI makes it cheap, otherwise leave the item out of the web build and say so in docs/web.md).
- A "Device" dropdown: "Any" (the default: listen to every MIDI input, including devices connected later), "None" (MIDI input off: the original's Remote MIDI Control off), then each input device by name.
- A "Channel" dropdown 1..16 (default 1): the Standard Mapping's remote channel (the original's preferences, docs/midi.md 2).
- The mapping is the Standard Mapping only (Quick Mapping later, task-188). MIDI notes follow the existing Options > Program Synth / Select Patterns mode, as in the original.
- The choice is saved in the settings file at once and restored at start.
- If the selected device disappears, the app switches to Any and shows a warning in the status bar; an error talking to the selected device (it fails to open or errors while open) also shows a status-bar warning. No panic, no modal box for these.
- The panel's MIDI LED (docs/ui_spec.md 3, drawn dark today) lights on MIDI input as in the original (find its timing in the disassembly; [C] with addresses or [G]).

Development happens on a Mac without MIDI hardware: a virtual CoreMIDI source, the IAC Driver, sendmidi/receivemidi. Pick the MIDI crate (e.g. midir) and justify it in the notes; Windows (WinMM) and Linux (ALSA) must build in CI (the Linux build may need libasound headers, which CI already has for audio). MIDI input is real-time: the callback must not block the audio thread; feed the Standard Mapping layer through the player's existing command path with timestamps as the plugin does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Options > MIDI Input... (standalone) has a Device dropdown (Any default, None, each input device) and a Channel dropdown (1..16, default 1); the choice is saved at once and restored at start
- [x] #2 MIDI from the chosen input drives the Standard Mapping on the chosen channel (patterns, step programming per the Program Synth / Select Patterns mode, switches, CCs), as the plugin's layer does
- [x] #3 A selected device that disappears switches to Any with a status-bar warning; an open error shows a status-bar warning; midir reports no error while an input is open, so a device that fails while open is detected when it leaves the device list and handled as a disappeared device; no panic
- [x] #4 The panel's MIDI LED lights on input as in the original, documented with addresses or [G]
- [x] #5 Tests cover the device choice, the fallback to Any and the port-to-layer path without a real port; a manual check with a virtual port (the Rust midi_source example, or sendmidi) on macOS is recorded with its commands
- [x] #6 docs/ui_spec.md and docs/midi.md describe the window and the behavior; Windows is checked with clippy via cargo xwin; Linux is checked by the CI run after the push (the supervisor appends its result to the notes)
- [x] #7 The user checks it
- [x] #8 cargo test --workspace, clippy and nightly fmt pass
- [x] #9 Help > Standard MIDI Mapping... shows the Standard Mapping (pattern notes per Select Patterns, Program Synth notes, switch notes, the CCs per device, the listening channel from Options > MIDI Input), its content tested equal to the layer's tables; docs/ui_spec.md has the item
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. RE: the MIDI LED in Rebirth.exe (the callback sub_408FD4, the transport poll sub_42A058); facts into docs/midi.md and docs/ui_spec.md section 3.
2. orb-player: midi_in.rs, the port side: the device choice (Any / None / a name), a Backend trait (list ports, connect with a lock-free Feed: an rtrb ring per connection plus a wake callback; the callback never blocks and never touches the audio thread), MidiIn (opens the chosen ports, rescans once a second, Any opens new ports and drops gone ones, a gone named device switches to Any with a warning event, an open failure is a warning event), the midir backend (native only), unit tests with a fake backend.
3. orb-ui: settings keys midi_input / midi_input_device / midi_channel (MidiChoice, saved at once, merged like audio); Options > MIDI Input... window (Device: Any, None, devices; Channel 1..16), standalone native only; App drains the rings each frame into the Standard Mapping (channel from the choice, mode from Options' keyboard mode), sends the commands through Link::send (as the panel's), applies the view actions (bank, focus, instrument, keyboard mode), marks the song modified for edits; warnings via App::notify (status line).
4. The MIDI LED: Panel::midi_until; the classic tables' transport.midi_led becomes an led row (frame 1, green, as 0x42A6BC); the modern skin draws led_transport_on over the panel (as the plugin's overlay). Lit for 300 ms after a message, as the original.
5. main.rs: the midir backend started with the saved choice, the egui context as the waker.
6. Tests: midi_in unit tests (choice, fallback to Any, open errors, rescan), settings round trip, a UI test through a fake backend to the panel (port-to-layer path), the LED. Manual check with a virtual CoreMIDI source.
7. Docs: midi.md, ui_spec.md (window, LED), web.md (no MIDI in the web build), plugin note. cargo test/clippy/fmt, Windows check, wasm check; build the app.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-acba5ac2f481263d9 (based on next, b4d4cd3).

RE of the MIDI LED (read-only headless copy of Rebirth.exe.i64, 2026-12-04), all [C] from the disassembly:
- The input callback sub_408FD4 calls sub_4091E5 first (0x408FF5), before the sync test, the Remote MIDI Control test and the channel test: every message the port delivers stamps this+0x504 (+321 dwords of the MIDI object) = sub_48D5E6() (0x4091F4). The MIDI object's ctor sub_40D1D2 zeroes it (0x40D28F).
- sub_48D5E6 calls slot +0x14 of dword_4DFB34, the WinMM import table built by sub_499090: slot 5 is GetProcAddress of the encoded name at 0x4D23C0, which decodes (b[j] -= b[j+1], from the end) to 'timeGetTime' (0x4D2360 decodes to 'WinMM.dll', 0x4D2370 to 'timeBeginPeriod'). So the stamp is in milliseconds.
- sub_4091FE: lit = now > last (0x409215 jle) && now < last + 300 (0x409226 add eax, 12Ch; 0x40922E jge). Signed compares.
- Its one caller is the transport's poll sub_42A058 (vtable entry 0x4BBF80), at 0x42A6AE: lit -> sub_424548(this+0x8C, 1) (0x42A6BC..0x42A6C7), else sub_424548(this+0x8C, 0) (0x42A6CE..0x42A6D9): the MIDI LED view's frame 1 (green; 12041's frames are off, green, red) or 0. The Sync LED (this+0xB8) right after takes sub_40B4EF's value (0x42A6E5..0x42A6F9, task-184).
=> The LED is green for 300 ms after the last message of any kind on the open port (any channel, also with Remote MIDI Control off), sampled at the transport's poll; never red.

Crate choice: midir 0.11.2. Why: the maintained cross-platform MIDI input crate with CoreMIDI (macOS), WinMM (Windows) and ALSA (Linux) behind one API; hot-plug works by listing again (MidiInput::ports, stable MidiInputPort::id); its Linux back end uses the alsa 0.11 crate cpal already links (CI already has libasound headers) and its Windows back end the windows 0.62 crate the workspace already has; new deps only coremidi/coremidi-sys on macOS (Cargo.lock: midir, coremidi, coremidi-sys plus android/winapi entries of targets we do not build). Its WinRT/JACK/winmidi2 features are off. Not used on wasm32 (a native-only dependency); Web MIDI would need a permission prompt and async access, so the web page has no MIDI item (docs/web.md section 6).

Design as built:
- crates/orb-player/src/midi_in.rs: Device {Any, Off, Named}, Backend trait (ports, connect with a Feed), MidiIn (opens per choice, rescans each SCAN = 1 s, Any opens new / drops gone inputs, a gone named input -> Event::Switched(Any, warning), an open failure -> Event::Warning once per port until it is unplugged or the choice changes), one rtrb ring of 1024 per open input, the driver callback only pushes (drops when full) and calls the wake (real-time bytes at most every 50 ms). midir_backend::Midir (native only). LED_TIME 300 ms, led_lit.
- crates/orb-ui/src/midi_window.rs: App::start_midi, midi_frame (each frame: poll, drain, LED via Panel::midi_until, map), midi_map (mapping channel from the choice, mode from App::key_mode, banks from the panel; Link::send for commands; view actions to the panel / key_mode; song edits mark doc.modified; transport notes act), midi_choose (saved at once), the window (Device: Any, None, inputs; Channel 1..16; In use).
- Settings keys midi_input (any/none/device), midi_input_device, midi_channel (crates/orb-ui/src/settings.rs MidiChoice).
- LED: classic.tsv and classic_1x.tsv row transport.midi_led kind bg -> led (Panel::led_lit handles it: 12041 frame 1 green); modern skin: led_transport_on drawn over the panel (as the plugin's overlay) when the theme is Modern and no fade runs.
- main.rs starts Midir with the egui context's request_repaint as the wake; --midi opens the window (developer option, like --audio).
- Backend: Send (the plugin's editor App must be Send; caught by clippy on orb-plugin).

Decided here (small, in the task's area): a named input that disappears switches to Any and the switch is saved (the user's 'switches to Any'); the transport notes (Play/Stop/Record/locate) act in the standalone app (the plugin skips them because the host owns the transport); a MIDI change of the song marks it modified as a mouse change does (the original's MIDI handlers send the panel's messages). The plugin's LED stays at 100 ms: follow-up task-375 (@agent-chore) to make it 300 ms.

Failed hypotheses / fixes on the way: my first UI test used CC 90 for mixer 2's level (it is CC 14) and note 95 for Select Patterns (95 is Program Synth, 96 Select Patterns) and note 66 for Play (69); the tests were wrong, the layer right.

Checks:
- Real CoreMIDI (no sendmidi/receivemidi installed on this Mac, nor MIDI Monitor; not installed): cargo test -p orb-player --test midi_virtual -- --ignored creates a midir virtual source, MidiIn on the Midir back end lists it, opens it, drains [B0 19 64] and [90 4B 64], and after the source is dropped the next scan switches to Any: 1 passed (0.71 s).
- Manual app run (scratch script): target/release/examples/midi_source & (the virtual source 'OpenRB-338 Test' playing CC 25 and 808 pattern notes each second); ORB_UI_CONFIG=<tmp>/manual.toml target/release/OpenRB-338 --midi --size 624x510 --screenshot out.png: the MIDI Input window shows Device Any, Channel 1, In use 'OpenRB-338 Test'; the 303-1 Cutoff knob at the source's value. Visual LED timing left to the user (criterion 7).

Final checks (after rebasing onto next 8681ce2): cargo test --workspace --no-fail-fast: 1407 passed, 0 failed, 9 ignored (among them the new midi_virtual, run by hand with --ignored: 1 passed). cargo clippy --all-targets -D warnings: clean. cargo +nightly fmt --all --check: clean. Windows: CL=-Wno-incompatible-pointer-types VCINSTALLDIR=/xwin cargo xwin clippy --target x86_64-pc-windows-msvc -p orb-player -p orb-ui --all-targets -- -D warnings: clean (the CL variable is scripts/build.sh's, for the vendored libvorbis). Linux: not cross-checked here (alsa-sys needs the target's pkg-config); midir's ALSA back end uses the alsa crate cpal already builds in CI. wasm: cargo clippy -p orb-web --target wasm32-unknown-unknown and -p orb-ui --lib: clean; cargo tree shows no midir in the web build. Test fixes on the way: tests/no_alloc.rs's lock grep caught the Mutex of the fake back end in midi_in's unit tests: moved them to src/midi_in/tests.rs (the grep skips tests.rs); tests/classic.rs's control-set comparison now lists the classic-only transport.midi_led. App: cargo build --release -p orb-ui; scripts/macos-dev-app.sh -> target/OpenRB-338.app (2026.1204.1144).

Criteria caveats: (2) step programming in Program Synth mode is not in the Standard Mapping layer yet (task-189), so the standalone does what the plugin's layer does: in Program Synth mode the notes 12..63 do nothing (tested). (5) sendmidi is not installed on this Mac; the manual check used the Rust virtual source (crates/orb-player/examples/midi_source.rs) instead, commands above. (6) Linux was not built here (no cross pkg-config for alsa-sys); it is proven only when CI runs on the merged branch.

Review round 1 (the user, 2026-12-04, through the supervisor): 'MIDI test works if Select Patterns selected': the window, the device choice and the mapping worked with the test source; Program Synth notes doing nothing is expected (task-189). next was merged into main and deleted: rebased onto main 861ca8e (task-375 kept). New from the user: Help > Standard MIDI Mapping..., a window that shows the Standard Mapping (pattern-select notes per Select Patterns, what Program Synth notes do, the switch notes, the CCs per device, the channel from Options > MIDI Input), kept equal to the layer's tables by a test; modelled on Help > Plugin Usage and Keyboard Shortcuts; standalone yes, plugin if cheap, web left out (or said why); ui_spec gets the item. Criterion 7 stays open until the user sees the window.

Review round 1 done: Help > Standard MIDI Mapping... (crates/orb-ui/src/midi_help.rs). The page is generated from the layer: CC 0..127 through control_change (names from link::controls reversed, values classified by probing 0..127: raw, 'off below 64, on from 64', a range, the instrument steps), notes through StandardMapping in both modes (state in song mode so the song-mode notes show), the pattern table from probing Select Patterns mode; drawn with plugin_usage::draw (made pub(crate)), headed 'Listening on channel N' from settings.midi.channel. Tests crates/orb-ui/tests/midi_help.rs hold it to docs/standard_midi_mapping.md: the mapped CC set (2.1 and 3 tables, 2.2 table, the 2.3/2.4 prose ranges) = the page's, names and values of 17 sample CCs, the 303 table's names, section 3's names, the pattern notes 12 + 13r, section 4's 33 notes function by function in both modes, nothing below 12 or above 96. Plugin: left out. Its Standard Mapping is off by default with no setting in the editor (docs/plugin.md 8; the plugin usage page deliberately omits it, task-208/209), and its pattern-mode notes are the plugin's own mapping (notes 0..31 on channels 1..4, Help > Plugin Usage), not the Standard Mapping. Web: left out (no MIDI), said in docs/web.md 6 and ui_spec 26. --midi-map developer option opens it (screenshot). Docs: ui_spec 18 (the Help table row and a paragraph), midi.md 6.2, web.md 6. Checks after rebasing onto main 861ca8e: cargo test --workspace 1411 passed, 0 failed, 9 ignored; clippy all targets clean; wasm32 clippy of orb-web and orb-ui lib clean; nightly fmt clean; target/OpenRB-338.app rebuilt (2026.1204.1248).

main moved to 4c3d61c (the web WebGL2 fallback) during the round: rebased onto it (no conflict). After it: cargo test --workspace 1417 passed, 0 failed, 9 ignored; clippy all targets, wasm32 clippy (orb-web, orb-ui lib), nightly fmt clean; Windows xwin clippy clean before this rebase (the new main commit is web-only).

The user's check (2026-12-04, through the supervisor): 'MIDI test works if Select Patterns selected' and, for Help > Standard MIDI Mapping, 'help window looks good'. Criterion 7 checked.

Review round 2 (the reviewer's first pass on 3f141fc, send back): (1) crates/orb-ui/src/main.rs:12 was 108 columns: the developer options line wrapped by hand, lines 31-33 tidied; no changed .rs line is over 100 columns now (awk check); docs/building.md's developer option table got --midi and --midi-map. (2) Criterion 3 reworded: an open error warns; midir reports no error while an input is open, so a device failing while open is seen when it leaves the device list and handled as a disappeared device (no polling workaround). (3) Criterion 5 reworded to 'a virtual port (the Rust midi_source example, or sendmidi)'. The commands used, from the worktree root: cargo build --release -p orb-ui -p orb-player --examples --bins; target/release/examples/midi_source & (the virtual source 'OpenRB-338 Test', CC 25, 808 pattern notes 43..50, note 75 each fourth second, channel 1 or the argument); ORB_UI_CONFIG=<scratch>/manual.toml target/release/OpenRB-338 --midi --size 624x510 --screenshot <scratch>/midi_window.png; and cargo test -p orb-player --test midi_virtual -- --ignored. The user ran the check with cargo run --release -p orb-player --example midi_source. (4) Criterion 6 reworded: Windows checked with clippy via cargo xwin; Linux is checked by the CI run after the push, whose result the supervisor appends here. (5) The commit body names both user checks of 2026-12-04. (6) New test the_page_has_no_fallback_rows (crates/orb-ui/tests/midi_help.rs): no '?', no '{', no Debug names (DeviceParam, MixerChannel, MixerGlobal, Timed, 'global ', Tb303, Tr808, Tr909, KeyMode() and no empty cell anywhere on the page, every CC row named: the fallbacks of device_name, cc_control and note_text are unreachable with the current mapping.

Round 2 checks: cargo test --workspace 1418 passed, 0 failed, 9 ignored; clippy all targets clean; wasm32 clippy of orb-web clean; nightly fmt clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Options > MIDI Input... in the standalone app (native; not in the plugin, not on the web page): Device (Any default, None, each input by name) and Channel (1..16, default 1), saved at once (settings keys midi_input, midi_input_device, midi_channel) and restored at start. The chosen inputs feed the Standard Mapping (channel from the window, notes by Options' Program Synth / Select Patterns, banks from the panel); its commands go through Link::send, the panel's path to the player's queue; view actions go to the panel; transport notes act; song edits mark the song modified. Ports: orb_player::midi_in on midir 0.11 (CoreMIDI, WinMM, ALSA), lock-free rtrb rings per input, nothing on the audio thread; rescans once a second; a gone named input switches to Any (saved) with a status-line warning; open failures warn on the status line; no box, no panic. Gap: midir reports no error while an input is open, so a device that fails while open is only detected when it leaves the device list, and is then handled as a disappeared device. MIDI LED from the disassembly [C]: green for 300 ms after any message (sub_4091E5 stamp in sub_408FD4, timeGetTime; test sub_4091FE; set by sub_42A058 at 0x42A6AE); classic tables' led row, the modern skin's lit part. Review round 2 (the reviewer): main.rs doc line wrapped, criteria 3, 5 and 6 reworded to what was done, a test that the Help page has no fallback rows. Review round 1 (the user, 2026-12-04): the MIDI check passed in Select Patterns mode; added Help > Standard MIDI Mapping..., generated from the mapping layer and tested against docs/standard_midi_mapping.md (standalone only; plugin and web left out, reasons in the notes and docs). Docs: midi.md 6, ui_spec.md 3/18/21/26, standard_midi_mapping.md, web.md 6. Tests: midi_in unit tests, orb-ui midi_input, midi_settings, midi_help, orb-player midi_virtual (real CoreMIDI, ignored by default, passed by hand). Workspace 1417 passed; clippy, wasm clippy, nightly fmt, Windows clippy via cargo xwin clean; Linux not built here: the CI run after the push checks it (the supervisor appends the result to the notes). Branch worktree-agent-acba5ac2f481263d9, one commit on main 4c3d61c. Follow-up: task-375 (the plugin's LED to 300 ms). The user checked it on 2026-12-04: the MIDI test works in Select Patterns mode, and the Help window looks good.
<!-- SECTION:FINAL_SUMMARY:END -->
