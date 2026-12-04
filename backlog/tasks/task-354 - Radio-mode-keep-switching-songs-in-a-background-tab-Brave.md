---
id: TASK-354
title: 'Radio mode: keep switching songs in a background tab (Brave)'
status: Done
assignee:
  - '@agent-complex'
created_date: '2026-12-01T16:17:00Z'
updated_date: '2026-12-02T08:00:00Z'
labels:
  - ui
  - player
milestone: m-6
dependencies: []
references:
  - crates/orb-ui/src/web.rs
  - crates/orb-player/src/lib.rs
  - docs/web.md
priority: high
type: bug
ordinal: 322700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user's report (2026-12-01, local Brave on desktop, radio mode on, the tab in the background): the web app switches a few songs, then playback stops until the tab is activated again.

Cause [G]:
- Radio mode's switch runs in the page's drawing loop (App::web_radio_frame, crates/orb-ui/src/web.rs). Since task-347 the player stops at the loop end, and the next song is opened and started only on the next drawn frame.
- A hidden tab gets no frames, and its timers are throttled. Chromium exempts a tab that is audible, judged by the measured output level: a context delivering zeros is not audible.
- While a song plays the tab is audible and frames keep coming, so the first switches work. At each switch the output goes silent (the stop, then the open, the load and the start). Once a silent gap, or a song's own silent tail, lasts long enough, the tab loses the audible state. It is then throttled or frozen, and the switch waits until the tab is shown.
- Before task-347 a background song just looped, so this didn't show.

What to do (the user's direction, 2026-12-01):
1. Measure first, in Brave through the Claude in Chrome extension (label it "Brave (via the extension)"):
   - radio mode in a hidden tab;
   - a log of when the page stops getting frames and timers, when the tab loses the audible state (if observable), and when each switch happens;
   - songs with silent tails of different lengths (a few seconds up to tens of seconds).

   Record the observed rules in docs/web.md.
2. The seamless switch in the audio thread (needed in any case, because the page can't be relied on to act while hidden):
   - while a song plays in radio mode, the prefetched next song and its mod are loaded into the player as a waiting song;
   - at the loop end the player starts the waiting song itself, with no stop and no gap;
   - the audio thread tells the page which song now plays (a worklet message), and the page catches up on its next frame: the document, the panel, the title, the address bar and the next prefetch;
   - if no song is waiting at the loop end (a slow download), the player stops as now and radio mode continues when the page runs again.

   This touches orb-player (a waiting song, the switch at the loop end, the snapshot or message) and crates/orb-ui/src/web.rs. With radio mode off, nothing changes. The desktop app and the plugin are untouched.
3. If the measurement shows silent tails still freeze the tab, compare these variants by the same measurement, and report them for the user to choose (a Decide task if not clear-cut):
   - (a) the real output played through an <audio> element (MediaStreamAudioDestinationNode as its source) with the Media Session API;
   - (b) a signal too quiet to hear (the lowest bit level) while radio mode is on in a hidden tab. It changes the output, so it is not bit-exact: it must be opt-in or limited to that case;
   - (c) a looping silent <audio> element, expected not to help, tested to confirm.

The user checks the result in Brave with the tab in the background for a long session (a review server on the LAN, as in task-347).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A measurement in Brave (via the extension) of a hidden radio-mode tab records when frames and timers stop and when the switches happen, with songs that end in silence; docs/web.md states the observed rules
- [x] #2 In radio mode the player switches to the prefetched next song itself at the loop end, with no silent gap, and the page catches up on its next frame; a test of the player shows the switch is sample-continuous and that nothing changes with radio mode off
- [x] #3 If silent tails still freeze the tab, variants (a) audio element with Media Session, (b) an inaudible signal, (c) a silent audio loop are measured and reported for the user's choice
- [x] #4 The user checks a long background session in Brave and reports radio mode keeps switching
- [x] #5 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Baseline measurement (main 03bd008 build) in Brave via the extension: a test collection of generated standard-kit songs (808 pattern, 120 bpm, 32-bar loops of 64 s, silent tails of 0, 6, 16 and 40 s by an 808 off event), an index from orb web-index with raw_base pointing at the local server; a logger injected into the page (timer ticks, rAF, visibilitychange, title changes, the app's state() each second); radio mode on, the tab hidden by opening another tab; about 10 minutes.
2. orb-player: a waiting song (Command::Next with an id and an engine, or none to clear it). At a loop end that StopAtLoopEnd stops, the audio thread makes the waiting song current and plays it at the next call (the msg 53 load of a stopped song plus Play, as the page's open does, with no page in between). Snapshot::next_started (the id of the waiting song last started). StopAtLoopEnd(false) and a Load drop the waiting song. Wire: ToWorklet::Next, the snapshot fields; remote::Player sends it. Tests in orb-player/tests/live.rs: the switch equals Load+Play sent at that call bit for bit, has no silent gap, and nothing changes with the stop off or no waiting song.
3. orb-ui web.rs: when the prefetch is done, read the song, build its engine with its mod's kit and send it as the waiting song; on a snapshot whose next_started is that id, adopt it as the open document without a load (Link: panel, patterns, tracks, kit; App settle: document, title, address, next prefetch). Clear the waiting song when radio mode goes off, the song is modified, or another song opens. If the measurement shows App::ui does not run in a hidden tab (eframe 0.37 calls only App::logic there), run the radio part from App::logic while hidden, with a repaint request to keep its timer going.
4. Measure again in Brave hidden; if silent tails still freeze the tab, measure variants (a) audio element + Media Session, (b) inaudible signal, (c) silent audio loop, and report them (a Decide task if not clear-cut).
5. docs/web.md (the observed rules, the switch), tests, nightly fmt, clippy native and wasm32 orb-web, cargo test --workspace; a LAN review server for the user's check (criterion 4 stays open).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a0156128d9eed10f3 (worktree .claude/worktrees/agent-a0156128d9eed10f3), based on main 03bd008.

Measurement (Brave via the extension, Chrome 157 UA, macOS, 2026-12-01; full rules in docs/web.md 9.5.3):
- A tab the extension drives is never hidden: after tabs_create, a window.open tab and a covering popup window it still reported visible with 120 rAF/s. Measured instead in popup windows opened from it with window.open (same origin, reachable through the opener's handle): those report hidden and are throttled for real. The app was started there through lab.html, a copy of index.html that pretends visible (Document.prototype.hidden/visibilityState getters, rAF as timers) until __unfake() fires visibilitychange.
- Test collection: 4 generated standard-kit songs (tools/rbs.py from tests/songs/diag/specs/808_bass.json, 120 bpm, loop 0..32 bars = 64 s, 808 off 0/3/8/20 bars before the end: silent tails 0/6/16/40 s), orb web-index with raw_base rewritten to the local server (scratchpad t354/gen.py, build.sh).
- Timer lab in a hidden popup (scratchpad t354/lab.js, 15 min): 100 ms setInterval and chained setTimeout(10) run at 1000 ms hidden and silent; a 440 Hz tone at gain 0.02 (30-90 s, 900 s on) unthrottles within 0.2 s; after it stops they stay unthrottled about 30 s (90 -> ~120 s; 360 -> ~390 s); 1 LSB square (180-240 s) no effect; 16 LSB (300-360 s) unthrottled; silent <audio> loop (720-780 s, variant c) no effect; MediaStreamAudioDestinationNode -> <audio> with mediaSession set, carrying zeros (780-900 s, variant a) no effect. No freezing, no 1/min intensive throttling in 15 min.
- eframe 0.37 hidden: setTimeout(10) loop and only App::logic, never App::ui (web_runner.rs request_animation_frame, app_runner.rs). The app had no logic, so web_radio_frame never ran hidden.
- Baseline (main 03bd008) hidden app popup: tail00 playing, hidden at 21 s; loop end ~65 s stopped it; 130 s with no frame (state() frozen at tick 7525, gen 2); timer gaps 1 s, then 2 s from 96 s (30 s after the song went silent). On show: first frame stopped at tick 0, next frame opened tail06 (gen 3).
Failed hypothesis: the [G] cause of the task (frames continue while audible, lost with silent tails) does not hold for eframe 0.37: no App::ui runs in a hidden page at all, audible or not; timers keep running once a second (10 s gaps after 5 min hidden in long silences), which is enough once the switch is in the audio thread and the radio part runs from App::logic.

Implementation:
- orb-player: Command::Next { id, song } (the waiting song) and Command::NextClear; Audio::next, next_due, next_started; render_call notes a loop end that stopped the song in this call and start_next() starts the waiting song at the end of that call (silence_all on the stopped song, new.play(), make_current: msg 53 on a stopped current song plus Play); Snapshot::next_waiting, next_started; StopAtLoopEnd(false) drops the waiting song; room_for: Next as a box command, NextClear/StopAtLoopEnd(false) one slot when a song waits; the switch waits for one free garbage slot.
- wire: ToWorklet::Next (tag 8, Load::write/read shared with Load), command NEXT_CLEAR 35, snapshot fields; worklet Host::build shared by Load and Next; remote::Player::load_message shared by Load and Next.
- orb-ui link.rs: Link::queue_next, next_waiting, clear_next, next_started (panel reset via show_song split out of load, kit, loaded tracks, tracks_from = the snapshot's generation; nothing sent).
- orb-ui web.rs: Radio::queued (Queued: id, behind doc, path, Opened, mod name, kit), queued_id, queue_for; web_radio_queue (after PREFETCH Done: read, resolve the mod without the error box, kit_samples, Link::queue_next); web_radio_started (Link::next_started + settle, console line); clears on radio off, other document, modified song, an end with no switch, worklet restart; App::logic -> web_hidden_logic while document.hidden (picked, web_radio_frame, link.sync, title, address, request_repaint while radio on). menu.rs: settle pub(crate).

Checked with the new build (same popup method, hidden 10 min): 9 switches 64.1 s apart (64.8 ... 577.7 s), the page's catch-up (console line, title, ?song=) within the second, across the 40 s silent tails; two 10 s timer gaps (385.1 s, 577.7 s) in the 40 s tails after 6 min hidden, each ended by the next song. On show: tail40 playing, generation 12, unapplied 0. Visible tab: the switch at 64.4 s seen in the first frame (gen 2 -> 3, tick 17, playing), panel playing.
Variants (a), (b), (c): measured in the lab (above); not needed, since the switch no longer waits for the page and the page runs once a second hidden whatever the output level. No Decide task.

Tests: orb-player live.rs the_waiting_song_starts_at_the_loop_end_with_no_gap (bit for bit equal to Load+Play queued after the end, peak > 1000 in the next call), without_a_waiting_song_or_the_stop_nothing_changes; wire.rs next_round_trip and the round trips.

Criterion 4: the user checked the review build in Brave on 2026-12-02 at http://localhost:8354/OpenRB-338/web/?radio=true (served on 127.0.0.1 by the supervisor) and said "looks good" (reported by the supervisor).

Review round 1 (send back), fixes:
1. web.rs race: App::web_radio_started now adopts the started song only while it is wanted. If the document changed since it was queued (q.behind != doc_serial), the page keeps the opened document and drops its link record (Link::clear_next; the open's Stop and Load reach the player after the switch, since a switch seen in a snapshot ran before them, and replace the started song). If the open song is modified, web_radio_keep_edited loads the edited song (song_for_save, convert, Link::rebuild_song, Link::reload: stopped at its start) into the player again and sets the radio-keeps-this-song status, so the panel and the player agree and the edits stay. No native test of web.rs: it is wasm-only (cfg target_arch wasm32); its Link part is tested natively (below).
2. Link::next_started: the panel's unforwarded events, the link's unsent backlog and a deferred pattern are now dropped instead of forwarded to the new song; the comment says so, and that commands sent before the switch that the player applies after it still reach the new song (the panel then follows the engine). Test orb-ui/tests/radio_next.rs a_started_waiting_song_drops_what_the_old_song_did_not_send (a tempo event left in the panel is dropped; the player and the panel show the new song's tempo, playing).
3. docs/web.md: the Brave visibility remark is [G] and says what was measured (the extension's tab stayed visible behind a new tab and behind a covering popup window), not a window state.
Also:
- room_for: NextClear and StopAtLoopEnd(false) take a slot (plus the pending song's kept slot) only when a song waits; without one they let go of nothing and fit as before (round 1 had them need a slot whenever a song was pending). Only radio mode sends either command.
- start_next's garbage guard is unreachable through commands: box commands need two free slots (three with a pending song) and let go of one, Play of a pending song takes the slot kept for it, so a free slot is always left for the start. Test the_waiting_song_starts_with_the_garbage_queue_at_its_floor shows it at the floor: 74 Pattern commands leave 1 free slot uncollected, the start takes it (0 left), the UI collects all 64 boxes, the 10 waiting patterns then apply. The guard stays as a guard.
- Tests a_stop_or_a_load_while_a_song_waits_keeps_it (Stop before the loop end keeps the waiting song, Play then starts it at the loop end; Stop+Load make the loaded song current and keep the waiting song, which that song's loop end starts) and next_clear_with_a_pending_song (NextClear with a pending song drops the waiting song, the pending song's Play switches, its loop end stops it with nothing started).
- "Sample-continuous" (criterion 2) rests on the_waiting_song_starts_at_the_loop_end_with_no_gap: every call's output equals, bit for bit, a reference where a Load and a Play are queued right after the loop-end call, and the call after the end has a peak above 1000 (the new song sounds at once).
Checks: cargo test -p orb-player -p orb-ui 644 passed, 0 failed, 3 ignored; clippy native and wasm32 (orb-web, orb-worklet) and nightly fmt clean.

Review round 2 (send back), fixes:
1. web_radio_keep_edited lost the edited song's tracks: song_for_save runs Link::refresh_tracks, which took the started song's tracks (its generation 2 >= tracks_from 1, next_started not called on this path) into link.loaded, and document::compose wrote them under the edited panel. Fix: Snapshot::next_generation (the generation the waiting song got when the player started it; on the wire after next_started), Link::refuse_next (forgets the waiting song and records that generation in Link::refused), refresh_tracks skips the refused generation; web_radio_started calls refuse_next on both refusals (another document, an edited song). This also covers the other-document case, whose open computed tracks_from before the switch took that generation. Link::next_started now sets tracks_from from next_generation. Test orb-ui/tests/radio_next.rs a_refused_waiting_song_leaves_the_open_songs_tracks: the open song's tracks stay in loaded_tracks after the started song publishes its own (generation 2) and refuse_next, and after the reload (generation 3) they are the open song's again.
2. The start_next comment (lib.rs) and the test comment no longer claim the garbage guard is unreachable: the page's commands cannot reach it (its loads send Stop before Load); other orders (a Load while a song plays, then its Play, with nothing collected) can in principle, and the guard is the safety net that defers the start then. Round 1's note that no sequence reaches it is superseded by this. docs/web.md 9.5.3 says the same.
3. docs/web.md 9.5.3: in the edited-song case the started song is heard until the Stop and Load apply: at most a frame visible, up to a timer tick (a second, or the 10 s gaps) hidden.
Checks: cargo test -p orb-player -p orb-ui 645 passed, 0 failed, 3 ignored; clippy native and wasm32 (orb-web, orb-worklet) and nightly fmt clean.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Branch worktree-agent-a0156128d9eed10f3, one commit on main 03bd008.

Measured in Brave via the extension (hidden popup windows, since a tab the extension drives never becomes hidden; docs/web.md 9.5.3): eframe 0.37 runs no App::ui in a hidden page, only App::logic at setTimeout pace, and the app had no logic, so radio mode stopped at the first loop end while hidden whatever the output level. Hidden timers run once a second; an audible output lifts the throttling within 0.2 s and for about 30 s after it goes silent; 1 LSB does nothing, 16 LSB counts as audible; a silent audio loop or a MediaStream audio element carrying silence change nothing; 10 s gaps seen after 6 min hidden in 40 s silent tails; no freezing in 15 min.

Change: the player starts the waiting song itself at the loop end (Command::Next / NextClear, Snapshot::next_started / next_waiting, ToWorklet::Next), bit for bit what a Load and a Play right after the end give, with no silent gap; the page queues the prefetched song as the waiting song, catches up when the snapshot names it (Link::next_started, settle), clears it on radio off, other document, modified song, worklet restart; App::logic runs the radio part while the page is hidden. With radio mode off nothing is sent and nothing changes.

Result: hidden 10 min, 9 switches 64.1 s apart, page catch-up within the second, across 40 s silent tails (baseline: stopped at the first loop end for good). Variants (a), (b), (c) measured and not needed; no Decide task.

Review round 1 (send back) fixed: the page adopts a started song only while it is wanted (same document, not modified; an edited song goes back into the player), Link::next_started drops the old song's unsent panel events and backlog, NextClear/StopAtLoopEnd(false) take a garbage slot only when a song waits, the docs remark tagged [G]; four tests added (three player, one link). Review round 2 fixed: a refused started song (other document, edited song) no longer gives its tracks to the open song (Snapshot::next_generation, Link::refuse_next), the garbage guard is described as a safety net, and the docs say the started song is heard until the reload applies; one link test added.

Tests: cargo test --workspace 1320 passed, 0 failed, 6 ignored; clippy native and wasm32 (orb-web, orb-worklet) and nightly fmt clean; after round 2 cargo test -p orb-player -p orb-ui 645 passed, 0 failed, 3 ignored, clippy and fmt clean. Criterion 4: the user checked the build in Brave on 2026-12-02 (http://localhost:8354/OpenRB-338/web/?radio=true, served on 127.0.0.1 by the supervisor) and said "looks good".
<!-- SECTION:FINAL_SUMMARY:END -->
