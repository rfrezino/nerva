---
status: accepted
---

# Rust seed compiler, bootstrap by conformance, interpreter first

The first compiler is written in Rust and runs Nerva on an interpreter; native backends come after the memory model (RFC-011) is accepted. The goal is to rewrite the compiler in Nerva. "Bootstrapped" means the Nerva-written compiler passes the same compiler conformance suite as the Rust one, run by the Rust interpreter; compiling itself natively is a later milestone. The Rust compiler stays in the repo as a pinned seed. The suite is language-neutral data files, not Rust unit tests, and compiler phases exchange versioned serialized forms so they can be ported one at a time.

## Considered Options

- Write the compiler in Nerva from day one: impossible without an existing compiler.
- Retire the Rust compiler after bootstrap: loses the oracle that shows the Nerva-written compiler behaves the same.
- Native backend before bootstrap: forces the memory model before the effects thesis is tested.
