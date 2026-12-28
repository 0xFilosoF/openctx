---
type: Decision
status: stable
---
# Durability

Persist the event ID before the first network call.
On recovery load the stored ID even if the caller proposes another one.
