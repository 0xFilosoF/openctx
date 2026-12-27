# 0007 · Project-local client ownership and edit hooks

Accepted for 0.2.0.

A user can replace several manual steps with `openctx add codex`. The
`setup.v1` report unifies preview, status and removal. The transaction
preflights confined file paths with directory handles. It rejects links and
unexpected content, checks preimages again before writes, publishes each file
atomically, and attempts rollback in reverse order on error. On Unix, keep
the existing access bits when replacing or restoring a file. Decline a
write that would overlap a global client directory or configuration file
selected by the host environment, even on first setup. Changing a file
during rollback leaves it for manual inspection. This is a local multi-file
operation. A process kill or machine failure can interrupt it. Inspect the
diff and status, then rerun the same command. Existing matching content
without an ownership record stays unowned.

A file-level overwrite would drop comments and unrelated hooks. Instead
`jsonc-parser` 0.34.2 (MIT) locates object and array boundaries, including
OpenCode comments and trailing commas. The TOML adapter validates both the
original and resulting tables. Only known inserted bytes can be removed.
A changed slot is preserved. A digest receipt keeps copies of personal
settings, tokens and hook bodies out of the bundle. Keep bundle roots
separate from the receipt, client configuration and Skill directories.
When clients share a directory, the last removal releases the owned Skills.

Hooks accept only the documented file operations and a matching post-pack
event. They inspect path fields or patch headers without shell interpolation.
Limit input to 1 MiB, targets to 128, the path packet to 16 KiB and response
time to six seconds inside the client's ten-second timeout. The local
temporary directory holds at most 64 recent scope digests per session. A
new snapshot or eligibility boundary invalidates reuse. The client owns the
session ID. No transcript or evidence is cached. An uncertain post event
leaves fallback active. These checks reduce missed lookups without changing
the protected CI trust boundary.

The original synthetic delivery golden and frozen gate must stay green.
Test losing a mandatory rule, repeated edits, hand changes, a shared directory
and rollback between writes. To revert, use `remove` with this version before
downgrading. Keep manually maintained settings and local documents. The
older `init` and `skill` commands remain available.
