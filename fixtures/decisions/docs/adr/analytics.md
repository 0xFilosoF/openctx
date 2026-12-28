---
type: Decision
status: stable
title: Metrics snapshots
---
# Metrics snapshots

The analytics exporter deletes old snapshots after seven days. It writes
only the top ten rows, with ties sorted alphabetically. This applies only
to metrics snapshots.
