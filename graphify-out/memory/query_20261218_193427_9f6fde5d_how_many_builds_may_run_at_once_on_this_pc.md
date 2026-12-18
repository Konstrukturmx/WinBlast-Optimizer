---
type: "query"
date: "2026-12-18T19:34:27.633813+00:00"
question: "How many builds may run at once on this PC?"
contributor: "graphify"
outcome: "corrected"
correction: "One build at a time; the older limit of 2 is replaced."
---

# Q: How many builds may run at once on this PC?

## Answer

Only one. Owner rule 2026-12-18: never run two cargo builds, tests or clippy runs in parallel, counting the main checkout, worktrees, subagents and other sessions. Reason: 16 GB RAM, paging to a slow disk. See AGENTS.md section 4.

## Outcome

- Signal: corrected
- Correction: One build at a time; the older limit of 2 is replaced.