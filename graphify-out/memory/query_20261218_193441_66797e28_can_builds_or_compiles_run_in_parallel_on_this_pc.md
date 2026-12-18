---
type: "query"
date: "2026-12-18T19:34:41.155777+00:00"
question: "Can builds or compiles run in parallel on this PC?"
contributor: "graphify"
outcome: "useful"
---

# Q: Can builds or compiles run in parallel on this PC?

## Answer

No. Owner rule (2026-12-18): one build or compile at a time, counting all sessions, subagents and worktrees. Parallel compiles use more RAM than usual and spill into the page file on a slow disk. Light work that does not compile may run in parallel.

## Outcome

- Signal: useful