# Service glossary

- Outbound dispatch sends one logical event to a subscriber. See [retry](docs/adr/retry.md) and [identity](docs/adr/identity.md).
- An attempt is one transport call. The diagnostics worker has a different [trace convention](docs/adr/traces.md).
- A machine report is the CI artifact. A console summary is a separate projection. See [CI reports](docs/adr/report.md) and [precision](docs/adr/precision.md).
- A ticket is a support record. See [retention](docs/adr/cleanup.md) and [legal holds](docs/adr/hold.md).
- Metrics snapshots belong to the [analytics archive](docs/adr/analytics.md).
