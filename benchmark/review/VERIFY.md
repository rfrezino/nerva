A reviewer reported this finding about the service in `{code}`. Try to refute it.

{finding}

Read the cited file and line, and whatever else you need in the code folder. The spec is
`{bench}/spec/quality/PROJECT.md` (changed by `CHANGE.md` and `REFACTOR.md`); the rubric is `{bench}/review/RUBRIC.md`.
Do not open other folders in `{bench}`.

- `confirmed: false` if the code does not do what the finding says, the spec allows it, the consequence would not
  happen, or the severity is clearly too high. When in doubt, refute.
- `confirmed: true` only if you saw the problem in the code yourself.
- `severity`: the severity you would give it (it may be lower than the reviewer's).
- `reason`: one sentence.
