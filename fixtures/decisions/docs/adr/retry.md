---
type: Decision
status: stable
title: Outbound retries
x-openctx-requires: ["/identity.md"]
---
# Outbound retries

A timeout can hide a successful send. All attempts for one event must use
the same event ID, including attempts after a worker restarts. Stop at
the first acknowledgement. A trace ID cannot replace the event ID.
