---
id: TASK-355
title: 'Radio mode: a Save in the frame of a switch takes the started song''s tracks'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-12-02T08:09:00Z'
updated_date: '2026-12-02T13:28:00Z'
labels:
  - ui
milestone: m-6
dependencies: []
references:
  - crates/orb-ui/src/link.rs
  - crates/orb-ui/src/menu.rs
  - crates/orb-ui/src/web.rs
priority: low
type: bug
ordinal: 323700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the final review of task-354 (2026-12-02) found a narrow residual. In radio mode the player starts the waiting song itself at the loop end (Snapshot.next_started, next_generation). The page refuses the started song when another document was opened or the open song was edited (App::web_radio_started, Link::refuse_next), and refresh_tracks then skips the refused generation.

But refresh_tracks is also called from song_for_save (crates/orb-ui/src/menu.rs, File > Save). If a Save runs before web_radio_frame in the frame where the switch first arrives, its first snapshot poll can take the started song's tracks into link.loaded before refuse_next runs, and the saved song gets the started song's tracks under the edited panel. It needs a Save in the one frame right after a switch, so it is very rare.

What to do: make Link::refresh_tracks (crates/orb-ui/src/link.rs) skip snapshot.next_generation while next_started names a song the page has not yet adopted or refused, or poll the radio switch before any menu action in the frame. Add a native test in crates/orb-ui/tests/radio_next.rs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A Save (song_for_save) in the frame where the player's started song first arrives keeps the open song's tracks; a native test in crates/orb-ui/tests/radio_next.rs shows it
- [x] #2 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a3025d9b62f9ae3fc

Root cause: Link::refresh_tracks (called by App::song_for_save) took the player's tracks of any generation >= tracks_from unless refused. Between the player starting the waiting song (Snapshot.next_started, next_generation) and web_radio_frame adopting (Link::next_started) or refusing (Link::refuse_next) it, a Save took the started song's tracks into link.loaded.
Fix (crates/orb-ui/src/link.rs): refresh_tracks skips the tracks of generation Snapshot.next_generation while self.next holds the waiting song whose id equals Snapshot.next_started (started, undecided). After adopt, next is None and tracks_from = next_generation takes them; after refuse, refused skips them.
Test: crates/orb-ui/tests/radio_next.rs a_save_before_the_switch_is_decided_keeps_the_open_songs_tracks: refresh_tracks every frame up to and after the switch, before refuse_next, keeps the open song's tracks. Verified it fails with the guard disabled (panic at the per-frame assert) and passes with it. All 3 radio_next tests pass.
Checks: nightly fmt clean, clippy native and wasm32 orb-web -D warnings clean, cargo test --workspace 1346 passed 0 failed.

Review round 1 (send back, one defect): Link::clear_next took self.next and sent NextClear without refusing a song the player had already started (radio off while queued, another document or a modified song, after web_radio_frame read `started`). The guard was then inert (next None), refused unset, so refresh_tracks/Save took the started song's tracks. Fix (link.rs clear_next): read the fresh snapshot; if next_started == the cleared song's id, set refused = Some(next_generation), as refuse_next does. Test clearing_a_started_waiting_song_leaves_the_open_songs_tracks in radio_next.rs: queue, wait for next_started == id, clear_next, refresh_tracks, expect the open song's tracks; it fails with the refusal removed (3 passed, 1 failed) and passes with it (4 passed). Rechecked: nightly fmt, clippy native and wasm32 orb-web clean, cargo test --workspace 1347 passed 0 failed.

Review round 2 (send back, same race): clear_next reads the snapshot, but the player can start the waiting song in a call that already drained its commands, after the link's read; the NextClear then arrives after the start and is a no-op, with refused unset and next None. Fix (link.rs): a new field `dropped: Option<u32>` holds the id of a waiting song clear_next dropped without having seen it started; refresh_tracks turns a later snapshot with next_started == dropped into refused = Some(next_generation) and clears dropped. Ids are never reused (web.rs web_radio_queue: queued_id.wrapping_add(1).max(1)), so a stale dropped matches no other song and needs no reset in queue_next or load. Test a_song_started_after_it_was_dropped_leaves_the_open_songs_tracks (radio_next.rs) is deterministic: a dry run finds the call that starts the song, the real run does Audio::drain, clear_next (snapshot still next_started 0), Audio::render_call (the start), then two calls and refresh_tracks; it fails with the dropped check disabled and passes with it.
Reviewer's question (worklet restart): the new worklet's generation counter does start over, but orb-player remote.rs adds generation_base (the old snapshot's generation) to Snapshot.generation and Tracks.generation, so those never coincide with a stale refused or dropped. FOUND A REAL GAP: Snapshot.next_generation was NOT offset (remote.rs:412), so after a restart it was in the worklet's own count while tracks.generation was offset: refuse_next, the undecided guard and clear_next compared different spaces and would have failed to match. Fix: remote.rs adds generation_base to next_generation too. Test a_waiting_song_started_by_a_new_worklet_has_the_offset_generation (orb-player tests/web_loopback.rs): after reconnect and a started waiting song, next_generation == generation == tracks().generation and > the old worklet's generation; it fails without the one-line fix. No reset of refused or dropped is needed at a restart: new generations are above every old one, and ids are unique.
Rechecked: nightly fmt, clippy native and wasm32 orb-web clean, cargo test --workspace 1349 passed 0 failed.

Review round 3 (send back, two defects). (1) Ids were reused: web_toggle_radio and web_radio_cancelled reset Radio to default, so queued_id restarted at 0 and the next song got id 1 again; a stale `dropped` (or `refused`) then matched the new, adopted song and hid its tracks (and recorded edits) for its whole life. Fixes: web.rs keeps queued_id across both resets (ids go on, never reused short of u32 wrap); link.rs queue_next clears `dropped` when it equals the new id (a narrower clear than dropping it on every queue: a different dropped id keeps its protection), and next_started clears `dropped` and a `refused` equal to the adopted song's generation. Test a_reused_dropped_id_does_not_hide_the_adopted_songs_edits (radio_next.rs): queue id 1, clear_next, queue id 1 again, adopt, record knob moves with Record on/off, then refresh_tracks must show recorded_revision() Some; it fails with the two link.rs clears removed and passes with them. (2) web_toggle_radio dropped r.queued without clear_next, so link.next kept the waiting song after radio off: now it calls link.clear_next() first (web.rs, as the other drop paths do). The undecided guard in refresh_tracks needs link.next to hold the song with id == next_started; clear_next, refuse_next and next_started all take it, so with radio off it cannot stay armed. web.rs is wasm-only: covered by the wasm32 clippy of orb-web, not by a native test.
Rechecked: nightly fmt, clippy native and wasm32 orb-web clean, cargo test --workspace passed (count in the commit message).

Review round 4 (one minor item): `dropped` was a single slot, so a second drop before the first late start was seen overwrote it. Now `dropped: Vec<u32>` bounded to DROPPED_KEPT = 4 (the oldest goes first): clear_next pushes the id, refresh_tracks turns each id that shows up as next_started into the refusal and removes it, queue_next removes an id equal to the new one, next_started clears them all. Test two_drops_before_a_late_start_leave_the_open_songs_tracks (radio_next.rs): song 1 starts in a call after the link dropped 1, queued 2 and dropped 2, all unseen (Audio::drain, clear_next, queue_next, clear_next, render_call); expects the open song's tracks. It fails with the collection reduced to one slot and passes with it. Rechecked: nightly fmt, clippy native and wasm32 orb-web clean, cargo test --workspace passed (count in the commit message).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Link::refresh_tracks no longer takes the tracks of a started waiting song before the page adopts or refuses it, so a Save in the frame of a radio switch writes the open song's tracks. New native test in crates/orb-ui/tests/radio_next.rs. Task-354's behavior and its two tests are unchanged. cargo test --workspace 1346 passed, 0 failed; clippy native and wasm32 orb-web and nightly fmt clean. Branch worktree-agent-a3025d9b62f9ae3fc, one commit.
<!-- SECTION:FINAL_SUMMARY:END -->
