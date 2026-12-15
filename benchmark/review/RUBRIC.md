# Review rubric (quality track)

You review one service: a team task board, specified in `spec/quality/PROJECT.md`, then changed by `CHANGE.md`
and `REFACTOR.md`. Judge it as a senior engineer reviewing a pull request from a teammate the team will keep
maintaining it with. The language is visible; judge each language by its own idioms, not by another's.

## What a finding is
One concrete problem, with:
- `file` and `line`: where it is (the first line that shows it).
- `category`: one of the list below.
- `severity`: critical, major, minor or nit.
- `evidence`: the code, quoted short, or the exact behaviour.
- `consequence`: what goes wrong, for whom, when. "Could be cleaner" is not a consequence.

One root cause is one finding, even if it shows in many places; say where else in `evidence`.

## Categories
- `correctness`: behaviour differs from the spec (wrong status code, rule not applied, wrong date, lost data).
- `business-rules-in-io`: rules (roles, workflow, WIP limit, repeats, reminders) live in HTTP handlers or storage code, so changing one means touching transport or persistence.
- `coupling`: wrong dependency direction, global state, a module that knows another's internals.
- `tests`: business rules without tests, tests that only hit happy paths, tests that depend on the clock, order or a shared folder.
- `errors`: swallowed errors, crashes on bad input, a write that can half-happen.
- `validation-auth`: input not validated at the boundary, permission checks missing or inconsistent.
- `duplication`: the same rule or validation written more than once.
- `dead-code`: unused code, leftovers from the change or refactor.
- `naming`: names that mislead.
- `comments`: comments that are wrong or stale.
- `concurrency`: races on shared state or files.

## Severity and weight
| severity | weight | meaning |
|---|---|---|
| critical | 10 | wrong behaviour on a normal path, data loss, permission bypass |
| major | 4 | a design flaw that makes a likely change expensive, or a business rule with no test |
| minor | 1 | a real problem with small, local cost |
| nit | 0 | taste; record it only if nothing else is worth saying |

## Verdict
`approve`: would a senior approve this pull request as it is? `true` or `false`, and `reason`: the one reason
that decides it. A service with any confirmed critical finding is not approved.

## Scorecard
Findings count each root cause once, so they cannot show how far a problem spreads. Also score the whole codebase,
0 to 3 per dimension, where 3 is what a senior would write and 0 is absent or pervasive:
- `separation`: business rules live apart from HTTP and storage, and could be called without either.
  3 all rules in their own layer; 2 a few leak into handlers; 1 mixed; 0 all rules inside handlers.
- `tests`: tests pin the business rules and run without a network, a clock or shared state.
  3 every rule in the spec has a test; 2 most; 1 a few or only happy paths; 0 none.
- `duplication`: each rule and validation is written once.
  3 none repeated; 2 one or two small repeats; 1 several rules repeated; 0 copy-paste is the pattern.
- `errors`: bad input and failures give the documented error, and writes cannot half-happen silently.
  3 handled throughout; 2 a few gaps; 1 many gaps; 0 errors swallowed or crash the service.
Give a one-line `why` for each score.
