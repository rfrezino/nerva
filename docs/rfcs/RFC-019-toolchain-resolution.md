# RFC-019: Toolchain resolution (the `nerva` launcher)

## Status
Draft. Foundational: part of how `nerva` is distributed from the first release.

## Summary
`nerva` on the PATH is a small, stable **launcher**. A project pins the toolchain it needs in `nerva.toml`; the launcher finds that version in a local cache, downloads and verifies it when missing, and runs it. Developers never install, select or switch language versions by hand, and two projects needing different versions work side by side on one machine.

## Motivation
Switching language versions per project is a daily pain in most ecosystems and is solved by extra tools (nvm, pyenv, rustup, asdf) the developer must install, learn and keep in sync with CI. Nerva resolves it by default: the project says what it needs, the tool makes it true. Customer impact: a new developer, an agent or a CI job runs `nerva run` in a fresh checkout and gets the same behaviour as everyone else, with no setup step.

This also protects RFC-000 decision 27: interpreter and binary must behave identically, so the version that checks and runs a program and the version embedded by `nerva build` must be the same pinned one.

## Design
- **Pin:** `[project] nerva = "0.4.2"` in `nerva.toml`. Exact `N.N.N`, no ranges (a range makes builds differ between machines). Packages and contracts may declare a minimum instead: `nerva = ">=0.4"`, using the RFC-015 requirement grammar.
- **Launcher:** the installed `nerva` binary. Its whole job is: find the nearest `nerva.toml` walking up from the working directory, read the pin, ensure `~/.nerva/toolchains/<version>/nerva` exists, `exec` it with the original arguments and environment. It contains no language logic and its contract with toolchains is only argv, environment and exit code, so it almost never needs updating.
- **No pin or no project** (`nerva new`, `nerva --version`, `nerva self ...`): the launcher runs the newest installed toolchain.
- **Resolution order:** `nerva +<version> <cmd>`, then `NERVA_TOOLCHAIN=<version>`, then the pin, then the newest installed.
- **Download:** a toolchain is an archive per target triple (for example `aarch64-apple-darwin`, `x86_64-unknown-linux-gnu`). Verification and unpacking reuse `nerva fetch` (RFC-015): archive sha256 must equal the source's, unpack to a temporary folder, rename into place only when verified, so a failed or interrupted download never leaves a half-installed toolchain. Concurrent launches take a lock on the version folder.
- **Lock file:** `nerva.lock` records the toolchain version and the sha256 per target triple. A mismatch with the source is a hard error, like a package checksum.
- **Source:** the registry hosts toolchains as an artifact kind (versions immutable, same withdrawal rules as packages). `NERVA_TOOLCHAIN_REGISTRY` overrides it; a release mirror or a local directory works for air-gapped use.
- **Modes:** downloading is silent by default on a developer machine, with one line on stderr naming the version and size. `NERVA_TOOLCHAIN=off`, or `CI=true`, makes a missing toolchain a hard error that prints the exact command to prefetch it: `nerva toolchain fetch`. CI should prefetch and cache `~/.nerva`.
- **Dependencies:** `nerva fetch` fails when the root pin does not satisfy a dependency's declared minimum, naming both.
- **Binary mode:** `nerva build` embeds the pinned runtime, so the delivered executable needs no launcher and no download.
- **Deliberately absent:** `install`, `use`, `global` and shell hooks. `nerva toolchain list` and `nerva toolchain fetch` are the only management commands; `nerva toolchain prune` removes versions no project in `~/.nerva/projects` references.

## Versioning
Nerva, its toolchains and its packages use semantic versioning 2.0.0.
- **Breaking means a conformance case changes.** A change is major when any previously passing conformance case now fails or behaves differently (this is also what keeps decision 27 checkable). Before `1.0.0` (`0.x`) there is no compatibility promise: the pin stays exact and `^0.2.3` means `>=0.2.3,<0.3` (RFC-015).
- **Pre-releases:** `1.0.0-rc.1` is accepted on a full `N.N.N`, ordered by semver precedence (`1.0.0-rc.1 < 1.0.0`, numeric identifiers below alphanumeric, compared left to right). A pin may name one. "Newest installed" uses this order. Build metadata (`+x`) is not accepted, because `+` is the launcher's version-override prefix.
- **A range never selects a pre-release** unless it names a pre-release of the same `N.N.N` (`>=1.0.0-rc.1` matches `1.0.0-rc.2` and `1.0.0`, not `1.0.1-rc.1`). `^1` and `*` skip release candidates.
- **Registry:** publishing a pre-release (toolchain or package) is accepted (migration `0008`). Versions sort by semver precedence, and a pre-release is never "latest" while a stable release exists (with none, the highest pre-release is). A dependency range resolves exactly as above, so `nerva fetch` never installs a pre-release for `^1`. The registry limits numeric pre-release identifiers to 9 digits and the whole version to 40 characters.

## Examples
Illustrative only.

```toml
# nerva.toml
[project]
name = "billing"
nerva = "0.4.2"
```

```
$ cd billing && nerva run .
nerva: installing toolchain 0.4.2 (aarch64-apple-darwin, 11 MB)
...program output...
$ cd ../ledger && nerva run .     # pinned 0.3.9, resolved independently
```

## Alternatives considered
- **Version manager the developer installs (rustup/nvm style):** the setup step and "which version am I on" problem remain. Rejected as the default.
- **Ranges for the toolchain pin:** non-reproducible across machines and CI. Rejected; ranges stay for packages' minimums only.
- **One global toolchain, language editions only:** does not help when the runtime or builtins change between versions, which decision 27 says must be verifiable.
- **Vendor the toolchain in the repo:** large, noisy diffs. Rejected; the lock file already gives integrity.

## Agent impact
Agents get a deterministic environment from the repository alone: no "wrong version" failures, no setup instructions to follow. A missing toolchain in an offline sandbox produces one actionable error, not a stack trace.

## Security and performance
- Downloaded executables are the sharpest supply-chain surface in the system. The sha256 in `nerva.lock` is mandatory for auto-download; a first-ever resolution (no lock yet) trusts the registry over TLS until RFC-016 adds signatures. Signature verification must be added to the launcher before toolchains are served from anything but the first-party registry.
- The launcher never executes anything it has not verified, and never follows redirects off the configured host.
- Cost: one stat and one `exec` per invocation when the toolchain is cached.

## Acceptance criteria
- Two projects pinned to different versions run on one machine with no manual step; each reports its own `nerva --version`.
- A missing version is downloaded once, verified, and reused; killing the download mid-way leaves no usable partial install.
- A tampered archive (sha256 mismatch against `nerva.lock`) is refused and nothing is installed.
- `CI=true` with a missing toolchain fails with the prefetch command and does no network call.
- A binary from `nerva build` runs on a machine with no launcher and no cache, and matches `nerva run` output on the conformance suite.
- A dependency whose minimum exceeds the project's pin fails `nerva fetch` with both versions named.

## Prototype implemented

A local-directory source only (no registry-hosted toolchains, signing or `self update` yet).

- Source layout: `<dir>/<triple>/<version>/nerva.tar.gz` (one file, `nerva-<version>-<triple>/nerva`) and `nerva.tar.gz.sha256` (hex), with `<dir>` from `NERVA_TOOLCHAIN_REGISTRY`.
- Store: `$NERVA_HOME` (default `~/.nerva`)`/toolchains/<version>/{nerva,archive.sha256}`; installs are staged and renamed, one installer per version (mkdir lock).
- The same binary is launcher and toolchain. The launcher sets `NERVA_TOOLCHAIN_ACTIVE=1` when it execs, so it never launches twice. `nerva toolchain ...` always runs in the launcher.
- Resolution: `+<version>`, `NERVA_TOOLCHAIN`, the pin of the nearest `nerva.toml`, then the newest of the installed toolchains and the running binary. `CI=true` or `NERVA_TOOLCHAIN=off` never download.
- The pin is also checked at the path argument (`nerva run services/registry` from another directory).
- `nerva.lock` holds `[[toolchain]]` entries (`version`, `target`, `sha256` of the archive) after the `[[package]]` blocks; `nerva fetch` keeps them.
- `[package] nerva` is a requirement (RFC-015 grammar) checked by `nerva package` and, against the root pin, by `nerva fetch`.

## Unresolved
- Hosting for the first release: registry artifact kind versus a release mirror.
- Launcher self-update policy (`nerva self update`) and how a launcher too old for a new toolchain archive format reports it.
- Windows target and path conventions for `~/.nerva`.
- Whether a pin to an older toolchain than the launcher's own should print a notice.
