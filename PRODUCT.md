# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack
Static HTML/CSS in `public-website/`, published to GitHub Pages by `.github/workflows/pages.yml` (existing, user-confirmed by prior work).

## Users
Engineers and tech leads who write or review backend code and work with AI agents. They judge a language by its code, its commands and its docs.

## Product Purpose
Nerva is an experimental, strongly typed backend language built so that good design (layers, contracts, dependency direction) is the natural way to write code, and so that AI agents can ask the toolchain for answers instead of spending tokens. The public page presents the idea, shows what exists today and invites feedback. Success: a visitor understands the idea in one scroll, sees real code and real command output, and tries it or gives feedback.

## Positioning
Goal: the first language built around AI agent interaction and development (an aim, not a claim of fact). Bet, unmeasured: with design in the compiler, even smaller and cheaper models write code a senior would accept (not only them: every model benefits). Rust made memory safety a property of the language; Nerva explores the same for code design. A package can be a contract (an interface) published on its own, not only an implementation. The toolchain answers structure questions (`explain`, `impact`, `graph`, `rename`, `review`) deterministically, which is the mechanism behind "fewer tokens for agents".

## Operating Context
Experimental, not a product. Backend only for now (services, APIs); frontend is out of scope. Projects run two ways that behave identically: `nerva run` (interpreter, no build step) and `nerva build` (one self-contained executable). Release CLI builds exist for Linux x64, Linux arm64 and macOS arm64. Repository: github.com/rfrezino/nerva (a personal project, not a FreshBooks product).

## Capabilities and Constraints
Verified by running them: `nerva new`, `check`, `test`, `run`, `explain`, `impact`, `inspect`, `rename --dry-run`, `test --affected`, `test --coverage`. Not run: `publish`, `fetch`, `build` of the demo, `review`. Wording avoids restrictive terms such as "enforce"; use "guides", "points the way", "by default". Do not name FreshBooks on the public page.

## Brand Commitments
Name: Nerva. Slogan: "Nerva: Code with intent". Voice: plain, honest about being experimental.

## Evidence on Hand
Real code and output: `docs/GUIDE.md` (a verified todo project, the E0501 and E0505 diagnostics, `explain` and `impact` output), `examples/`. Absent, must not be fabricated: benchmark numbers (a `benchmark/` folder exists but its results were not read), users, testimonials, performance or token-saving figures, version or release numbers.

## Product Principles
- Show real code and real command output before any claim.
- Say "experimental" plainly; promise nothing that has not been run.
- Describe what the language guides and makes easy, never what it forbids.
- Lead with the problem engineers already feel, then the idea, then the proof.
- Agents are first-class readers: what is deterministic is answered by the toolchain.
