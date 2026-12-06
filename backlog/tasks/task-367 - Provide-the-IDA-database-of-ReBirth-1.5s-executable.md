---
id: TASK-367
title: Provide the IDA database of ReBirth 1.5's executable
status: Done
assignee:
  - '@pingw33n'
created_date: '2026-12-03T12:02:00Z'
updated_date: '2026-12-04T08:25:00Z'
labels:
  - re
dependencies: []
priority: low
type: task
ordinal: 334700
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Why: the user (2026-12-03) needs the IDA database of ReBirth 1.5's executable to reverse engineer the 1.x panel layout for the classic skin of 1.x mods (task-368). Only ReBirth 2.01's databases exist today (ida/ReBirth.dll.i64, ida/Rebirth.exe.i64, outside git).

What: the user provides an analyzed IDA database of the ReBirth 1.5 executable, plus its DLL if 1.5 has one. It goes in the same local, untracked ida/ folder, and the user tells the supervisor the paths. Agents open read-only copies only; the databases are never committed or saved.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The ReBirth 1.5 IDA database is in the local ida/ folder and its path is recorded in this task
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The user provided the database on 2026-12-04 at ~/rebirth_1.5/ReBirth_1.5.exe.i64 (with ReBirth_1.5.exe next to it), outside the repository instead of ida/. Agents open a read-only copy and never save it.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Provided by the user on 2026-12-04: ~/rebirth_1.5/ReBirth_1.5.exe.i64 and ReBirth_1.5.exe.
<!-- SECTION:FINAL_SUMMARY:END -->
