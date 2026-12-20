.PHONY: install test build perf site friction quality quality-summary quality-image quality-docker start stop

# Rebuild and reinstall the `nerva` CLI (and the agent docs embedded in it) from this checkout.
# --locked is required: without it dependencies need a newer rustc.
install:
	cargo install --path language/crates/nerva-cli --force --locked

build:
	cargo build

test:
	cargo test --workspace

# Quick runtime benchmark (benchmark/perf): `nerva run` vs built binary, best of RUNS, on a release build.
RUNS ?= 5
perf:
	cargo build --release -p nerva-cli --locked
	python3 benchmark/perf/run.py $(RUNS)

# The public website (public-website/): serve it, rebuild on changes under tools/website and docs/rfcs|adr,
# and reload the browser. `make site PORT=9000` picks another port.
PORT ?= 8765
site:
	python3 tools/website/serve.py $(PORT)

# Quality benchmark (benchmark/QUALITY-PLAN.md): agents build, change and refactor the task board per lane x model.
# Run it from a plain terminal, not from inside an agent session (the agents need bypassPermissions, which a nested
# session does not get). It reinstalls `nerva` first so the Nerva lane uses this checkout. The agents run with all
# permissions allowed. Pick cells with: make quality LANES="nerva go python" MODELS="anthropic/claude-haiku-5-5" RUNS=3
LANES ?= nerva go
MODELS ?= anthropic/claude-haiku-5-5
RUNS ?= 1
# The Claude CLI is not used for benchmark agents: opencode only.
AGENT ?= opencode
quality: install
	benchmark/runner/quality-local.sh "$(LANES)" "$(MODELS)" $(RUNS)

# Quick, cheap feedback loop (about $1.20 and 10 minutes): one Nerva build on Haiku (through
# opencode), then the diagnostics the agent hit. MODEL picks another opencode model; PHASES=build,change,refactor
# runs all three (about $2 and 20 minutes). No quality review.
MODEL ?= anthropic/claude-haiku-5-5
PHASES ?= build
friction: install
	START=90 BENCH_PHASES=$(PHASES) benchmark/runner/quality-local.sh "nerva" "$(MODEL)" 1
	python3 benchmark/runner/friction.py nerva-$$(basename $(MODEL) | sed s/^claude-//)-90

quality-summary:
	python3 benchmark/runner/summarise.py quality

# The same, inside a container (benchmark/docker/Dockerfile), so the agents' broad permissions only reach the
# container and the mounted repository, and laptop settings do not apply. Needs Docker.
# Haiku through opencode: export ANTHROPIC_API_KEY, then
#   make quality-docker
# The image builds nerva from this checkout, so rebuild it (make quality-image) after language changes.
# Native architecture, whatever DOCKER_DEFAULT_PLATFORM says: emulation slows every agent build and test.
BENCH_PLATFORM ?= linux/$(shell uname -m | sed 's/x86_64/amd64/;s/aarch64/arm64/')
quality-image:
	docker build --platform $(BENCH_PLATFORM) -f benchmark/docker/Dockerfile -t nerva-bench .

quality-docker: quality-image
	@if [ "$(AGENT)" = opencode ] && [ -z "$$ANTHROPIC_API_KEY" ]; then echo "export ANTHROPIC_API_KEY first"; exit 1; fi
	docker run --rm --platform $(BENCH_PLATFORM) -v "$(CURDIR)":/repo -e ANTHROPIC_API_KEY nerva-bench \
		/repo/benchmark/runner/quality-cells.sh "$(LANES)" "$(MODELS)" $(RUNS) $(AGENT)

# The registry dev stack under Tilt (Postgres in Docker, migrations, API, web app, website): `make start`, `make stop`.
start stop:
	$(MAKE) -C services/registry $@
