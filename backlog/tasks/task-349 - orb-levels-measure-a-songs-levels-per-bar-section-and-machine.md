---
id: TASK-349
title: 'orb levels: measure a song''s levels per bar, section and machine'
status: Done
assignee:
  - '@agent-worker'
created_date: '2026-12-01T11:01:00Z'
updated_date: '2026-12-01T12:56:00Z'
labels:
  - cli
  - docs
milestone: m-6
dependencies:
  - TASK-344
references:
  - crates/orb-cli/src/main.rs
  - docs/composing.md
priority: medium
type: feature
ordinal: 318700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: five test runs (2026-12-01) of agents composing songs from `orb help composing` (task-344) showed that agents cannot listen, so they measure renders. The guide gives a standard-library Python script, levels.py (per bar: peak, RMS, brightness, "silent"/"CLIPS" marks, optional per-16th RMS). Each agent still wrote its own scripts for:
- per-section summaries over bar ranges;
- solo renders of one machine (a merge document turning the other channels' switches off, then from-json and render per channel);
- reading FLAC as well as WAV.

The last agent asked for `orb render --solo 303-1` and a built-in levels command.

Goal: a public orb command that measures a song or a render, so the guide can replace levels.py and the solo recipe with one command. A shape to start from (the agent may refine it, and must keep it simple):
- `orb levels SONG.rbs|RENDER.wav [--range A:B] [--steps] [--solo 303-1|303-2|808|909] [--sections 1:8,9:24,...] [--json]`.
- Given a song, it renders internally, as orb render does, with the same options for mods. --solo renders with the other channels off.
- Per bar it prints the peak and RMS in dBFS, the brightness as levels.py defines it, and the silent/CLIPS marks (silent below -60 dBFS; each bar's window starts 64 frames early, as levels.py does). --steps adds the RMS per 16th. --sections prints one summary line per range. Bars are numbered as song positions counted from 1, matching task-348.
- --json gives machine-readable output.

When done, update `orb help composing` section 10 to use it, keeping a note that any audio tool also works, and replace the levels.py tests with tests of the command.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 orb levels measures a song (rendering it) or a WAV/FLAC render, per bar: peak, RMS, brightness, silent and CLIPS marks, as orb help composing's levels.py does; bars numbered as song positions from 1
- [x] #2 --steps, --range, --solo (one machine, the other channels off) and --sections (summaries over bar ranges) work; --json gives the same data machine-readably
- [x] #3 orb help composing section 10 uses orb levels instead of levels.py and the solo merge recipe; its tests use the command
- [x] #4 orb levels --help documents it; cargo test --workspace, clippy and nightly fmt pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. New bin module crates/orb-cli/src/levels.rs and Cmd::Levels in main.rs. Render via Renderer::render (same mod options, idle blocks, --range as in render); read WAV/FLAC with compare.rs's wav_samples and flac_samples (claxon is already a dependency, no new crate).
2. Port levels.py's definitions exactly (windows 64 frames early, Python's half-even round, peak/RMS both channels, brightness from the left channel, silent below -60, CLIPS at 32767); bars printed as song positions (loop start / 768 + 1); --steps, --solo (mixer enabled bytes of the other channels zeroed), --sections (inclusive printed ranges), --json.
3. Check against levels.py on the guide's examples (byte-identical output), solo against the old merge recipe.
4. Section 10 of docs/composing.md uses orb levels; songjson.rs tests use the command; a new test for --solo, --sections, --json, FLAC, range numbering and the refusals; README line.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Branch: worktree-agent-ae5aea90601a7158d

Evidence. On the guide's first example (126 BPM, 16 bars), the old levels.py (extracted from the guide before the edit) and orb levels print byte-identical text: per bar (diff empty), with --steps (diff empty), on the WAV with --tempo 126 and on the FLAC render, and the acid line solo: orb levels first.rbs --solo 303-2 equals levels.py on the render of the old merge recipe (diff empty). Script: scratchpad cmp.sh.
Definitions kept as levels.py: window starts 64 frames early, Python half-even rounding, peak and RMS over both channels, brightness of the left channel, silent below -60 dBFS, CLIPS at 32767, steps cut the nominal window in 16. Differences in the numbers: none. Additions: bars are printed as song positions (a song's first bar is loop start / 768 + 1; --range 8:12 prints bars 9 to 12, a file starts at 1); a section line prints "bars A-B" with the peak, RMS and brightness over the whole range (the windows tile, so it is the span from the first window's start to the last window's end); JSON gives null for minus infinity.
Choices: --range keeps orb render's meaning (from 0, END exclusive) and is refused for a WAV/FLAC (--solo too); --sections takes printed bar numbers, both ends included, and replaces the per-bar lines; a WAV/FLAC needs --tempo. No new dependency: claxon was already in orb-cli (compare.rs's flac_samples and wav_samples are now pub(crate); wav_samples checks the fmt chunk: 16-bit stereo PCM).
Tests: songjson.rs: the guide test now runs orb levels (examples' bars, silent song, entry bar, the acid line's bright rising on --solo 303-2, per-16th spread); new orb_levels_measures_a_song_by_bar_section_and_machine (WAV and FLAC equal the song's lines, range numbering, steps, solo equals the recipe, sections, json, refusals). The python script and the solo example are gone from section 10 (6 JSON examples remain).
Checks: cargo +nightly fmt --all --check, cargo clippy --all-targets -- -D warnings and cargo clippy -p orb-web --target wasm32-unknown-unknown -- -D warnings clean; cargo tree -p orb-cli has no alsa or cpal; cargo test --workspace: 1301 passed, 0 failed.

Review round 1 (send back), fixed in the amended commit: (1) wav_samples refuses a rate other than 44100 (error "48000 Hz, expected 44100"; help says 44.1 kHz only); (2) --tempo is refused for an .rbs; (3) --tempo must be 1 to 1000 BPM (inf, 1e300, 0.5 tested); (4) examples count assertion back to >= 6; (5) --steps with --sections is refused; (6) help says --solo CHANNEL; (7) wav_samples accepts WAVE_FORMAT_EXTENSIBLE 16-bit stereo with the PCM subformat (tested with a built header). Tests added in orb_levels_measures_a_song_by_bar_section_and_machine. Rerun: fmt check, clippy, orb-web wasm32 clippy clean; cargo test --workspace 1301 passed, 0 failed.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
orb levels measures a song (rendered as orb render does, same mod options) or a WAV/FLAC render per bar with levels.py's exact numbers: byte-identical output on the guide's first example, plain and with --steps, on WAV and FLAC, and --solo 303-2 equal to the old merge recipe. Bars print as song positions; --range, --steps, --solo, --sections and --json work. orb help composing section 10 uses the command and keeps a note that any audio tool works. Tests: songjson.rs uses the command, plus a new test for solo, sections, json, FLAC and refusals. cargo test --workspace: 1301 passed, 0 failed; fmt, clippy and wasm clippy clean; orb-cli has no alsa or cpal. No new dependency. Branch worktree-agent-ae5aea90601a7158d, one commit.
<!-- SECTION:FINAL_SUMMARY:END -->
