# 0017 · Make command overrides explicit

A saved byte budget used to conflict with a complete token limit on the
command line. Keep the existing request schema. Selecting a different unit
explicitly replaces the inherited limit and its companion fields. Reject
conflicting flags in a single invocation. Missing token profiles still fail.
Reject `index build --as-of` because indexing has no eligibility clock.
These changes leave the default query and the frozen retrieval split intact.

A local lookup cannot prove an agent uses the same executable. Compare
canonical paths for the current process and the first PATH candidate.
Report only an advisory enum in setup.v1. Metadata and Unix mode bits cannot
prove effective permissions. Comparing paths can flag a copy or a hard link.
Avoid launching a second binary from an untrusted search directory.
A client round trip is still needed.

A new command for every budget unit would duplicate the pack interface.
Silently accepting an unused clock could mislead historical evaluations.
To roll back, remove the optional advisory and return to one budget unit
per request file with matching flags. No bundle migration is required.
