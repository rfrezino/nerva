# Nerva: Code with intent

*What if the language made good design the natural way to write code?*

## The problem we have always had

Since programming languages began, we have worked with generic, open languages. They leave the cognitive load of organizing code to the developer: making it

- readable
- maintainable
- loosely coupled
- and so on.

This skill is a large part of what separates a junior from a senior. Hundreds of books, patterns and conventions exist for one goal: better code. Around them we built guardrails, automated or not, and many of them compete with each other.

Honestly, I don't think we have mastered it as a group. Some individuals write great code, but there will always be new joiners. It is hard to join a codebase and absorb everything its maintainers decided, then deliver clean hexagonal code with well-organized dependencies, unit, integration and acceptance tests in place, and contracts respected.

So we have two options to onboard people: let mediocre code slide in, or raise the bar so high that only a few developers can contribute. That has been our reality for ages.

## Then AI arrived

It is awesome. It works well in many projects and, most of the time, delivers above-average code. But we know what happens next:

- **Review fatigue.** We are swamped by pull requests. To keep up, we review quickly and approve, because the volume we can now ship is too valuable to slow down. Over time our codebases become less understood by their own maintainers, and some bad code gets through.
- **Inexperienced agentic coding.** Without someone explicitly asking for a good pattern, architecture or test coverage, AI delivers what was requested, often as one big chunk of code.
- **Prompts are not enough.** Even with plenty of docs and instructions in the prompt, AI still hallucinates and misses from time to time.

## What people are trying

- splitting pull requests by area of change
- adding more linters to the PR pipeline
- repositories full of knowledge bases and prompts
- hiring developers just to clean up after AI
- writing extensive documentation, since nobody knows everything and we still have to explain the system to PMs

These help, but they are all patches around the problem.

## The cost is growing

Developers look at code less and less. It only matters when they do look, for an incident or any other reason, and that is exactly when they should not meet vibe-coded spaghetti.

AI pays for it too. Messy, intertwined code with different expectations in the same place costs more tokens and more time. Every change drags a bigger context footprint, which makes the codebase harder for humans and AI alike.

## The idea

Rust's guardrails around memory made a whole class of problems rare, and we see how useful and powerful that is.

**What if a programming language did the same for code design?**

A language where layering, dependency direction and contracts are not conventions to remember, a linter to configure or a review comment to write, but something the language itself understands and guides you through. Where a new joiner, a senior or an AI agent gets the same structure by default, and the easiest code to write is also the well-organized one.

## Nerva

That is what I am experimenting with in **Nerva**. Today it is an experimental language, built to discuss the idea and to see how far we can take it. For now it is focused on backend solutions: services, APIs and the code behind them. Frontend is out of scope for the moment.

You can see it in code in the [Nerva guide](docs/GUIDE.md): a small billing project, the package manager (interfaces and implementations can both be published) and how agents work with the `nerva` commands.

It is not a product and it makes no promises yet. I would like your feedback: does this problem match what you see in your teams, and would a language that guides design change how you work?
