---
type: Decision
status: stable
title: Durable outbound identity
---
# Durable outbound identity

For a new event persist its ID once, immediately before the first send.
A stored ID takes precedence over a fresh proposal and needs no new write.
An empty queue of attempts must have no side effects.
