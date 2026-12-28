# 0015 · Use existing OKF without rewriting producer files

A plain OKF concept with a type is searchable by text and addressable by ID.
OKF 0.3 does not assign arbitrary URIs to workspace files. Repository exporters
can supply more precise information. When a code_file concept has source_path
and omits x-openctx-paths, use a validated relative path as a literal match.
Escape glob metacharacters. The hint does not read a target, grant access,
set trust, or make the document mandatory. Explicit path metadata wins.
This is an input adapter to the existing lexical-v2 path signal, with no
change to weights or to the format of a packet.

Treating every URI, source citation or Markdown filename as a project path
would introduce false positives. A reviewed workspace policy can associate
any existing ID with a file pattern independently of its producer. Use it
when a document is mandatory. The check report counts mapped concepts
across all statuses separately from documents eligible for retrieval.

The frozen corpus passes unchanged. The importer test covers read-only
adoption, literal brackets, impact, filtering and the explicit override.
Removing the source_path adapter restores the previous behavior without
changing any producer files. An agent should send task alone until it knows
the files, then use their exact names before editing. Tool errors include
a safe request example without copying input values.
