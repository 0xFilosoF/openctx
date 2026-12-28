---
type: Decision
status: stable
x-openctx-requires: ["/GLOSSARY.md", "/adr/identity.md"]
---
# Retry after a timeout

A timeout may hide a successful operation. Redeliver the same
[event](../GLOSSARY.md) to let the receiver ignore duplicates.
Stop on the first acknowledgement.
