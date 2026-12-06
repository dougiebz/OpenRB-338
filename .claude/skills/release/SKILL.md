---
name: release
description: Cut an OpenRB-338 release up to a draft on GitHub - delete old drafts (after asking), push the release tag, wait for release.yml's draft, and rewrite its notes into New Features, Bugfixes and Other Changes. Never publishes. Use only when the user asks for a release or runs /release.
---

# Cutting a release

The user tests and publishes the release by hand. This skill stops at a draft with
human-readable notes. Background: docs/building.md, "Cutting a release", and
`.github/workflows/release.yml` (the `release` job, "draft release").

Before starting, check that main is pushed (`git rev-list --count origin/main..main` is 0) and
that the latest CI run on it passed. If not, tell the user and stop.

## 1. Delete old draft releases (ask first)

List the drafts:

```
gh release list --limit 30 --json tagName,name,isDraft,createdAt \
  --jq '.[] | select(.isDraft) | "\(.tagName)\t\(.name)\t\(.createdAt)"'
```

- If there are none, go on.
- If there are any, **ask the user before deleting** (AskUserQuestion): list each draft's tag,
  title and date, and whether its tag also exists on origin (`git ls-remote --tags origin TAG`).
  Offer to delete the draft only, or the draft and its tag. Delete exactly what the user
  approves:
  `gh release delete TAG --yes` (draft only) or `gh release delete TAG --yes --cleanup-tag`
  (draft and remote tag; also `git tag -d TAG` locally).
- Never delete a published release, and never delete anything the user did not approve.

## 2. Push the release tag

- The tag is `v` + the UTC time to the minute, `v<YYYY.MMDD.HHMM>`, matching
  `^v[0-9]{4}\.[0-9]{4}\.[0-9]{4}$` (release.yml's `prepare` rejects anything else).
- Tag main's head, unless the user named another commit:

  ```
  TAG="v$(date -u +%Y.%m%d.%H%M)"
  git tag "$TAG" && git push origin "$TAG"
  ```

- Tell the user the tag and the commit it points to.

## 3. Wait for the draft

- Find the run: `gh run list --workflow release.yml --limit 5 --json databaseId,headBranch,event`
  (its headBranch is the tag). Watch it to the end with `gh run watch RUN --exit-status`, run in
  the background.
- If a job fails or is cancelled (for example a macOS runner shortage), report which one. Rerun
  only the failed jobs (`gh run rerun RUN --failed`) if it looks like infrastructure. A real
  build failure goes to the user; do not retag.
- When it passes, check that the draft exists with its 15 assets:
  `gh release view TAG --json isDraft,assets --jq '.isDraft, (.assets | length)'`.

## 4. Rewrite the notes

The draft's body is `scripts/changelog.sh`'s commit list. Replace it with notes written for
users.

- **The range:** the previous *published* release is the one before. Find it with
  `gh release list --exclude-drafts --limit 1`. Read `git log --no-merges PREV..TAG`, without
  the `backlog:` commits, and each commit's task (`Task:` lines; `backlog task view`) where the
  subject alone is unclear.
- **Only net changes since the previous release.** A bug introduced and fixed within this cycle
  is not a bugfix: leave both out. The same goes for a feature added and then removed. Judge
  every entry against what users of the previous release have.
- **Three sections, in this order:**
  - **New Features:** grouped under bold subheadings by area (for example **Plugin**, **Web
    app**, **Pattern editing**);
  - **Bugfixes:** fixes of bugs that the previous release had;
  - **Other Changes:** behavior changes, removals, renames, compatibility notes and test
    coverage.
- **Style:** follow the latest published release's notes
  (`gh release view PREV --json body --jq .body`):
  - one bullet per user-visible change, the feature's name in bold, then what the user can do;
  - plain words, no task ids, commit hashes or internal names;
  - 303/808/909, never the Roland names;
  - mention anything a user must do on upgrade (a removed format, a renamed file).
- Show the user the notes first, then write them:
  `gh release edit TAG --notes-file FILE` (a file in the scratchpad). Never change `--draft`.

## 5. Hand over

Report the draft's URL (`gh release view TAG --json url --jq .url`), the tag, the asset count and
anything skipped or rerun. The user tests and publishes it.
