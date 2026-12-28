# 0021 · Upgrade recognized project Skills

Accepted for 0.3.0. Extends [project-local ownership](0007-setup.md).

Repeating `add claude` after an upgrade used to reject both Skills
installed by 0.2.0. A user following the upgrade guide received exit 7
even with a clean checkout. Accepting any digest supplied by a project
would let a modified receipt claim the user's own instructions.

For each fixed Skill path, require an existing client registration for
that directory and a whole-file creation record with no fragments.
The current file must match its recorded digest and a known earlier
version of **that same guide**. Record reviewed digests for the published
0.2.0 files and the 0.3.0 previews in `Guide::previous_digests`.
Check digests against the corresponding Git blobs whenever the list grows.

Run the ordinary preflight and retain the original bytes for rollback.
Preview reports both hashes without writing. An upgrade records the new
digest with the same transaction. The last registered client can also
remove an unchanged, recognized previous Skill. Unrecognized or edited
files block installation and survive removal. Existing compatible files
without ownership remain unowned. The standalone `skill install` command
still requires explicit replacement for a different file.

The regression fixture comes from `v0.2.0` with `add claude --no-mcp
--no-hooks`. Tests cover a preview, a second install, edited files,
mismatched and forged records, and a shared directory. To downgrade,
remove the managed integration with the newer binary first, preserve
the knowledge and restore the older configuration layout.
