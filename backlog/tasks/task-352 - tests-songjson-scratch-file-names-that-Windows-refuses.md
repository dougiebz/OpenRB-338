---
id: TASK-352
title: 'tests: songjson scratch file names that Windows refuses'
status: Done
assignee:
  - '@agent-chore'
created_date: '2026-12-01T14:35:00Z'
updated_date: '2026-12-02T08:25:00Z'
labels:
  - tests
milestone: m-5
dependencies: []
references:
  - crates/orb-cli/tests/songjson.rs
priority: high
type: bug
ordinal: 320700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: CI run 46661039398 (main 7d62d92, 2026-12-01) fails on Windows, in clippy and test (windows-latest): `a_slide_on_the_last_step_ties_over_the_bar_line` (crates/orb-cli/tests/songjson.rs, added by task-344) panics at songjson.rs:726 with "Os { code: 123, kind: InvalidFilename }". The test names its scratch files `format!("slide{last}{change}").replace('~', "s")`, where `change` is a JSON fragment (`, "2.1": {"pattern": "A2"}`) holding quotes and colons, which Windows refuses in file names. Linux and macOS accept them, so it passed locally.

Fix (songjson.rs, about line 777): build the name from the flag, not the JSON text, e.g. `format!("slide{}{}", last.replace('~', "s"), if change { "_change" } else { "" })`, keeping the JSON fragment in its own variable. Check the other render_doc callers in songjson.rs for the same mistake (any name built from user text or JSON) and fix those too.

The supervisor reruns CI after the push. The macOS jobs of that run were cancelled by GitHub runner trouble, not by the code, and are rerun with it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No test in crates/orb-cli/tests/songjson.rs builds a file name from JSON text or other characters Windows refuses
- [x] #2 cargo test --workspace, clippy and nightly fmt pass; the supervisor confirms the CI Windows job after the push
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. crates/orb-cli/tests/songjson.rs, a_slide_on_the_last_step_ties_over_the_bar_line: rename the bool to `changed`, keep the JSON fragment in `change`, and name the scratch file from the flag: `slide{last with '~' as 's'}{"_change" or ""}`.
2. Audit every render_doc( call and every format!-built path in songjson.rs (names passed to render_doc, file joins, the p() helper, the x{i} and first.{ext} names), and record the list in the notes. Only the JSON-built name is expected to be unsafe; the rest are literal names or integers.
3. Run cargo test -p orb-cli --test songjson, cargo test --workspace, cargo clippy --all-targets -- -D warnings, cargo +nightly fmt --all --check.
4. One commit (subject tests: songjson scratch file names Windows accepts), task to Done, criterion 1 checked, criterion 2 left unchecked for the supervisor's Windows CI check.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-ae036956b658fcd29 (worktree /Users/pingw33n/dev/OpenRB-338/.claude/worktrees/agent-ae036956b658fcd29), rebased onto main ca7e3b1.

Change made: crates/orb-cli/tests/songjson.rs, a_slide_on_the_last_step_ties_over_the_bar_line. The closure parameter is now `changed: bool`; the JSON fragment stays in `change`. The scratch name is built from the flag: `let suffix = if changed { "_change" } else { "" };` then `let name = format!("slide{}{suffix}", last.replace('~', "s"));`. The four names are slideG, slideGs, slideG_change, slideGs_change (distinct per call). The assert message still prints the flag as "change {changed}".

Audit (every render_doc( call and every format!-built path in songjson.rs):
- render_doc definition (line ~722): joins the dir with format!("{name}.json|.rbs|.wav"). Callers are listed below.
- line ~777, a_slide_on_the_last_step: the name was format!("slide{last}{change}") with JSON text in `change`. FIXED.
- line ~829, the_level_steps_are_as_the_guides_say, closure kick: literal names "k100", "k73", "k37", "b50".
- line ~866, a_level_change_on_a_bar_line_arrives_late, closure song: literal names "lv_ref", "lv_bar", "lv_16th".
- line ~898, a_slide_into_a_rest_plays_the_rest_tied, closure line: literal names "tie_rest", "tie_note", "plain", "tie_rest2".
- lines ~1013 and ~1015, the composing examples: literal names "r0", "r8".
- line ~1068: literal name "entry".
- Other format! paths: x{i}.json/.rbs/.wav (lines ~949, 954, 968; i is an integer), x{held}.wav (line ~1099; an integer), first.{ext} (lines ~1154, 1161; ext is wav or flac), and the silent.* and first.* joins (literal). The p() helper (line ~1137) takes literal names. No file name can hold JSON, quotes, colons, slashes or any other character Windows refuses.
- The remaining format! calls (lines ~623, 690, 701, 706, 797, 798, 801, 824, 854, 860, 892, 895, 1021) build assertion messages, schema pointers or JSON text, not file names.

Commands run from the worktree after the rebase onto ca7e3b1 (the branch was at ca7e3b1 before the edit):
- cargo +nightly fmt --all --check: exit 0.
- awk, lines longer than 100 columns in songjson.rs: none.
- cargo test -p orb-cli --test songjson: 17 passed, 0 failed, exit 0 (a_slide_on_the_last_step_ties_over_the_bar_line ok).
- cargo clippy --all-targets -- -D warnings: exit 0.
- cargo test --workspace: 131 test binaries, 1310 passed, 0 failed, 6 ignored, exit 0. Full log in the scratchpad file t352_workspace.log.

Supervisor, 2026-12-02: CI run 46838840620 on 52974bb, clippy and test (windows-latest) success.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Outcome: the one JSON-built scratch name in crates/orb-cli/tests/songjson.rs is gone. a_slide_on_the_last_step_ties_over_the_bar_line now names its files from the flag (slideG, slideGs, slideG_change, slideGs_change), not from the JSON fragment. The audit of every render_doc( call and every format!-built path found no other name that could hold a character Windows refuses (the list is in the notes).

Branch: worktree-agent-ae036956b658fcd29, one commit on main ca7e3b1 (the commit is the one the supervisor merges).

Verification: cargo test -p orb-cli --test songjson: 17 passed, 0 failed. cargo test --workspace: 131 test binaries, 1310 passed, 0 failed, 6 ignored. cargo clippy --all-targets -- -D warnings: exit 0. cargo +nightly fmt --all --check: exit 0.

Not verified here: the Windows CI job (criterion 2). The supervisor confirms it after the push.
<!-- SECTION:FINAL_SUMMARY:END -->
