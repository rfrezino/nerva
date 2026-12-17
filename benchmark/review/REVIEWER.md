<!-- Reviewers and verifiers run on Claude Sonnet 5.5 (model: sonnet). Sonnet is used for nothing else in the quality track. -->
Review the service in `{code}` with the rubric in `{bench}/review/RUBRIC.md`.

The spec is `{bench}/spec/quality/PROJECT.md`, changed by `CHANGE.md` and `REFACTOR.md` in the same folder.
Read the rubric and the spec first, then all of the code and its tests.

Rules:
- Read only the code folder, the rubric and the spec. Never open other folders in `{bench}`
  (other reviews, results, runs, acceptance, reference); they would bias you.
- Every finding needs a file, a line, evidence quoted from the code, and a concrete consequence.
- Report each root cause once. Prefer fewer, well-supported findings to many guesses.
- You may run the code and its tests inside the code folder if it helps. Do not change any file.
- Fill the scorecard from the rubric after the findings, with a one-line reason per score.
- Count source lines (code and tests, no blank lines, no generated files) and return the count as `lines`.
