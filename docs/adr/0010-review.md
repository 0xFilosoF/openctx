# 0010 · Keep implementation evidence separate from approval

A path hit or changed file identifies possible reviewers without establishing a decision. A versioned proposal handoff carries the scope and sanitized references. The evidence input pins the code revision, paths and knowledge snapshot. The author supplies citations. The reviewer can record a conflict, reject an alternative or override the original action with a cited reason.

Automatic edits could copy verification to a new claim or overwrite unknown extensions. Keep the CLI read-only. The [review workflow](../review.md) uses a separate draft branch, strict checks and a targeted pack. Tests cover a rejected alternative, stale handoff, first draft, human override and replay. Existing impact output remains stable. Roll back by removing the new command and schemas and reverting the author Skill. Existing OKF files need no migration.
