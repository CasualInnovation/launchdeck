---
status: doing
depends: [T-07, T-08, T-10, T-11]
---
# T-13 - Performance measurement

## Goal
Measure the prototype against the budgets in `docs/architecture.md` and record where it stands, so future requirements start from numbers.

## Acceptance criteria
- [x] A repeatable script or documented procedure in `docs/` measures: cold start to window and to live prompt, project switch time, markdown open (warm and first view), mermaid time, RSS of the app and per extra terminal and WebKit, and idle CPU with 5 projects loaded.
- [x] Results are recorded in `docs/findings.md` as a table with budget, measured value and pass/fail.
- [ ] Key-to-pixel feel is compared with the user's terminal again (human judges).
- [x] Any budget missed has a one-line cause and a proposed follow-up (not necessarily fixed here).

## How to verify
Run the procedure twice, show the table, and have the human confirm the comparison.
