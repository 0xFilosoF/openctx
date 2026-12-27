---
type: Rule
title: Retry
x-openctx-paths: ["src/delivery/**"]
x-openctx-roles: ["backend"]
verified:
  - by: human:fixture
    at: "2026-11-30"
---
Reuse the original event ID on every attempt.
