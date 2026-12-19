# Nerva for VS Code

Syntax highlighting for `.nrv` and `.nrvt`. Try it: `ln -s "$PWD" ~/.vscode/extensions/nerva-language` then reload VS Code.

Highlights the declaration words (`usecase`, `infra`, `host`, `contract`, `composition`), the header clauses (`satisfies`, `fills`, `needs`, `extends`, `from`), `self` (an own-class call such as `self.handle`), and the control words (`match`, `spawn`, `scope`, `return`).

**Go to definition.** Cmd/Ctrl+click (or F12) on a class, `Class.fn`, `self.fn`, usecase, contract or type name opens its declaration. It runs `nerva definition <project> <symbol>` (own code, packages, and the standard library: its source is written to `~/.nerva/std/`), so `nerva` must be on the PATH or set as `nerva.path` in the settings. A parameter or a `let` jumps to its declaration in the enclosing function. Not followed: argument names (`items:` in a call), names inside test files, and anything `definition` does not know.

On `fills api_shell.routes` the slot id jumps to the code that calls the slot class (for example the host calling `Routes.table`), or to the slot's entry in the blueprint (its `nerva.toml` or the kept `BLUEPRINT.json`) when nothing calls it.
