---
id: TASK-350
title: Remove index.json (format 1) from the Pages build
status: To Do
assignee:
  - '@pingw33n'
created_date: '2026-12-01T11:39:00Z'
updated_date: '2026-12-01T11:54:00Z'
labels:
  - ui
  - cli
  - tools
  - docs
milestone: m-6
dependencies:
  - TASK-346
references:
  - scripts/build-web.sh
  - .github/workflows/pages.yml
  - crates/orb-cli/src/webindex.rs
  - docs/web.md
priority: medium
type: chore
ordinal: 319700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: task-346 made the page fetch index-v2.json and kept index.json in format 1 beside it, only for the web apps deployed before 2026-11-30 (they read index.json and refuse format 2). GitHub Pages serves old files from cache and open tabs keep the old app, so the file stays for a while. The user decides when it has been long enough; one release cycle is suggested.

What to do (after the user says go):
- Remove --output-v1 and webindex::format_1 from crates/orb-cli (src/webindex.rs, src/main.rs, tests/web_index.rs format_1_beside_format_2).
- Remove --index-v1 from scripts/build-web.sh and its use, and the --output-v1 argument, in .github/workflows/pages.yml.
- Update docs/web.md section 8.5 and docs/building.md (the web build bullets) to say index.json is gone; old apps then show their "cannot download index.json: HTTP 404" box.
- Check that the site has no index.json after a deploy.

Note for task-348 (drop of the columns last_event_bar and loop_start_bar): format_1 derives format 1 from format 2, so once last_event_bar is gone from format 2, index.json can no longer be derived from it. If task-348 lands before this removal, it must also drop index.json, or keep the column in the v1 derivation.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 No index.json in the site after a deploy; --output-v1, format_1 and --index-v1 are gone; docs/web.md 8.5 and docs/building.md updated
<!-- AC:END -->
