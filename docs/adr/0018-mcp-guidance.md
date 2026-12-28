# 0018 · Guide authors when drafts are excluded

[Initial collection](0016-initial-evidence.md) can populate an entire
workspace with draft references. A successful empty lookup may be the first
thing a new contributor sees. An author may also try to read a just-written
draft by ID. Both cases need a next step that respects the project's review
process.

Keep the four [read-only tools](0006-local-mcp.md) and their existing
eligibility rules. When draft filtering is in effect, an empty pack or
search gets an additional text block if all indexed documents are drafts
or the result already reports a draft omission. The block contains static
guidance and no document identifiers, paths, task strings or text. It
does not assert a relevant draft exists. Omit the hint if it would exceed
the server's 256 KiB result limit. The packet budget covers the canonical
evidence. The structured result and its first JSON text copy stay unchanged.
A client that reads only structured data can follow the reader Skill.

For an explicit get blocked by draft status, keep exit 4 and `NO_MATCH`
and suggest an authorized local preview in the error message. Resolve
replacements and check the same exclusion reason used by the workspace.
Keep trust and expiry errors distinct. Mandatory groups still fail when
unavailable. The host controls selection defaults, and callers cannot
relax them through tool arguments. A command printed in a hint grants
no access. The owner still reviews the proposed behavior and its sources.

Adding an audit flag for every MCP caller would expand access. Attaching
guidance inside a packet would change the CLI comparison and budget.
The stdio tests cover empty, mixed and draft-only workspaces, host trust,
local preview and subsequent ordinary delivery. No ranking or corpus
changes are needed. Revert the adapter and reinstall the previous Skills
to remove the guidance. Knowledge files stay unchanged.
