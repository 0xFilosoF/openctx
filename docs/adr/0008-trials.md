# 0008 · Separate evidence delivery from agent outcomes

The frozen retrieval gate measures selection. A scripted tool call can test delivery, but a successful call cannot establish compliance. Keep agent experiments in a separate Python contributor harness with versioned task, session, observation and report contracts. The trusted host owns execution, access, hidden tests and human judgement. Use independent trees, a seeded order and repeated tasks. This avoids embedding agent runtimes and credentials in the CLI or including transcripts in OKF.

The [baseline](../trials.md) records 45 scripted sessions and no real-task outcomes. Requiring a model in ordinary CI would make offline verification and independent reproduction harder. Keep the 50-task study opt-in. Roll back by removing the contributor checks, runner and associated schemas together. No workspace data needs migration.
