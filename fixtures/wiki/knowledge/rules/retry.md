---
type: Rule
title: Retry a delivery
status: stable
verified: [{by: "human:fixture", at: "2026-11-30"}]
sources: [{resource: "urn:fixture:retry-decision"}]
---
**Keep the original event ID on every retry.** If the first attempt used `evt-42`, use `evt-42` again on the second attempt.

The internal audit label is delivery-job.
