---
id: TASK-346
title: >-
  Pages: index-v2.json for the new app, index.json kept in format 1 for deployed
  apps
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-11-30T17:13:00Z'
updated_date: '2026-12-01T11:54:00Z'
labels:
  - ui
  - cli
  - tools
  - docs
milestone: m-6
dependencies: []
references:
  - crates/orb-cli/src/webindex.rs
  - crates/orb-ui/src/web.rs
  - scripts/build-web.sh
  - .github/workflows/pages.yml
  - docs/web.md
priority: high
type: bug
ordinal: 315700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the Pages deploy of 2026-11-30 (run 46468872273, main at 1bee17b) published index.json in format version 2 (task-338 added four columns: mode, loop_on, loop_start_bar, loop_bars). A web app of the previous version still running or cached in a browser reads index.json, refuses version 2 (crates/orb-ui/src/collection.rs: "a format or version it does not know is an error"), and loses the collection. GitHub Pages serves the old app's files from cache for a while, and open tabs keep the old app, so users see a broken collection after each format change. The user's rule (2026-11-30): the old index must stay published for some time after a format change.

What to do:
- Versioned file names from now on. The page fetches `index-v<N>.json`, its own format version (crates/orb-ui/src/web.rs INDEX_URL), so v2 now reads `index-v2.json`. A future format bump changes the name, and the old name keeps serving the old apps.
- Keep `index.json` in format 1 for the apps already deployed. `orb web-index` gains an option to also write the format-1 file, the same rows without the four new columns and with "version": 1, exactly as task-338's parent commit wrote it. Check that by diffing against an index built with that commit's orb on the same parts.
- scripts/build-web.sh `--index` copies the v2 index as `index-v2.json` and the v1 as `index.json`. Take the v1 from a second argument, or have build-web.sh call orb to derive it, whichever is simpler. pages.yml writes both.
- Document in docs/web.md and docs/building.md:
  - the versioned names;
  - that `index.json` (format 1) is kept for the apps deployed before 2026-11-30 and removed by a later task. File that task: @pingw33n, no milestone or m-6, "remove index.json (format 1) from the Pages build", to run after the user decides it's been long enough. Suggest one release cycle.
- The page's fetch of the index should bypass stale caches (it already sets RequestCache::NoCache for some fetches; check the index's).
- Tests: the format-1 output matches the old layout (columns and version), and the page reads index-v2.json (a unit test of the URL constant, or the fetch path).

Urgent: the live site is broken for old tabs until this deploys. Keep it small.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The page fetches index-v2.json; the Pages build publishes index-v2.json (format 2) and index.json (format 1, byte-identical in layout to what the previous orb wrote for the same parts, checked by a diff)
- [x] #2 docs/web.md and docs/building.md describe the versioned names and the kept format-1 file; a follow-up task to remove index.json exists for @pingw33n
- [ ] #3 cargo test --workspace, clippy (native and wasm32 orb-web) and nightly fmt pass; after the merge the supervisor deploys and checks both files on the live site
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. webindex::format_1 derives format 1 from the format 2 text (drops mode, loop_on, loop_start_bar, loop_bars by name, version 1); orb web-index --output-v1 FILE writes it. 2. Page: collection::INDEX_URL = index-v2.json (INDEX_VERSION const, unit test ties it to webindex::VERSION); the fetch already uses RequestCache::NoCache. 3. build-web.sh --index copies index-v2.json, new --index-v1 copies index.json; pages.yml passes both. 4. docs/web.md 8.5, docs/building.md. 5. Follow-up task to remove index.json.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-a9842186adbbe2f2e

Format 1 diff: built the orb of e09ce14^ (f796a46) in a scratch worktree, ran it and the new orb with --output-v1 on the real collections (rb-songs/songs 6492 songs, rb-mods/mods 394 mods, commits 6e0b92e and bfbd8c9). cmp old1.json new1.json: IDENTICAL, 1037877 bytes, sha256 126bb53e43a4239fb8c33591a8cab18853cce2c7672896ed268a4cb907034788 for both. The format 2 file is 1134674 bytes, version 2. Scratch worktree and target removed.
Fetch cache: web.rs load_index already sets RequestCache::NoCache on the index fetch; kept, documented in web.md 8.5.
Tests: cargo test --workspace all ok (no failure); new: orb-cli tests/web_index.rs format_1_beside_format_2 (columns, version, rows equal the v2 rows minus the four columns, the rest equal) and orb-ui collection::tests::index_file_name_has_the_version. clippy --all-targets -D warnings, clippy -p orb-web wasm32 -D warnings and nightly fmt --check are clean.
For task-348: format_1 derives v1 from v2 by column name, so dropping last_event_bar from v2 leaves v1 underivable (v1 has it); noted in the follow-up task-350, which removes index.json altogether.
Not checked (criterion 3, second half): after the merge the supervisor deploys Pages and checks both files on the live site (index-v2.json version 2, index.json version 1, an old tab and a new tab loading the collection).

Review round 1 (send back): fixed the 103-column arg attribute in main.rs, the section reference in build-web.sh (8.5), format_1 now errors on a non-array row, a row whose length differs from song_columns, and a missing songs (unit tests in webindex.rs), the commit subject names tools; task-350 got the docs label.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The page now fetches index-v2.json (collection::INDEX_URL, unit-tested against webindex::VERSION). orb web-index --output-v1 FILE writes the format 1 index (webindex::format_1); on the real collections it is byte-identical to the output of the orb of e09ce14^ (1037877 bytes, same sha256). build-web.sh --index copies index-v2.json and the new --index-v1 copies index.json; pages.yml passes both. docs/web.md 8.5 and docs/building.md describe the names and the kept format 1 file. Follow-up task-350 (@pingw33n, m-6) removes index.json later. cargo test --workspace, both clippies and nightly fmt pass. Criterion 3 is left unchecked: after the merge the supervisor must deploy Pages and check both files live. Branch worktree-agent-a9842186adbbe2f2e, one commit.
<!-- SECTION:FINAL_SUMMARY:END -->
