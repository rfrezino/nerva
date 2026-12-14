# RFC-041: Comments live inside scopes

## Status
Built (owner direction, 2026-12-14). Error code E0621.

## Summary
A comment on its own line is legal only inside a scope: anywhere in a function or test body, or in the leading lines right after the `{` of a class, contract, record, composition or `test for` block. A comment above a declaration, between members or loose in the file is E0621. A comment trailing code on its line is always fine.

## Motivation
Comments floating above a function or loose in a file drift away from what they describe and repeat what the name, the description and the types already say. Nerva spends keywords to make code explain itself; a comment is for the why the code cannot show, and it belongs next to that code.

## Design
1. **The rule (E0621).** `nerva check` reports every own-line comment outside a function or test body that is not in the leading zone of its block. Error only: there is no autofix, because the checker cannot know which declaration a loose comment belongs to.
2. **Leading zone.** Comments before the first member of a class are the class's. The formatter prints them at the top of the class followed by a blank line, so a second format pass agrees.
3. **Trailing comments** and body-less declaration comments are not restricted: we cannot control them, so the agent docs instruct not to repeat what the code says.
4. **Functions** may carry comments anywhere in their body.

## Examples
```
// loose: E0621
class Main {
  // class lead comment: fine

  fn run() -> integer {
    // fine
    0 // fine
  }
}
```

## Alternatives considered
- Autofix by moving the comment into the next declaration: guesses the owner; rejected.
- Forbid all comments: too strict for the why-comments that are useful.

## Agent impact
`docs/agent/syntax.md` states the placement rule and says not to repeat what names, descriptions and types already say; `errors.md` lists E0621.

## Security and performance
None.

## Acceptance criteria
Conformance `syntax/comment_outside_scope` (E0621) and `syntax/comment_inside_scope_ok`; nerva-fmt tests for the lead block.

## Unresolved
Sweeping existing sources for comments that duplicate a usecase description is a manual cleanup.
