---
type: Rule
title: Reserve inventory
x-openctx-paths: ["warehouse/reserve/*.rs"]
x-openctx-roles: ["backend"]
x-openctx-requires: ["/quantity.md"]
---
Lock each SKU during checkout. [More](inspect.md)
