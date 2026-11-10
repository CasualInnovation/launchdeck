---
status: todo
depends: [T-09, T-12, T-13]
---
# T-14 - Week of use and findings

## Goal
Answer the vision's hypothesis with real use, then decide: keep, rewrite or drop.

## Acceptance criteria
- [ ] The human uses the app for real work for about a week; the agent only supports fixes the human asks for.
- [ ] A short log of friction points and wins is kept in `docs/findings.md`.
- [ ] Each pass/fail criterion in `docs/vision.md` (Hypothesis and Success criteria) is marked pass or fail with evidence.
- [ ] A decision is recorded: keep and plan an MVP, rewrite parts (for example the terminal per ADR 0002), or drop.
- [ ] Docs (vision, architecture, ADR statuses) are updated to match what was learned; accepted ADRs change from proposed to accepted.

## How to verify
The human reviews `docs/findings.md` and states the decision.
