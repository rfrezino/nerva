.PHONY: install test build site friction quality quality-summary quality-image quality-docker

# Rebuild and reinstall the `nerva` CLI (and the agent docs embedded in it) from this checkout.
# --locked is required: without it dependencies need a newer rustc.
install:
	cargo install --path language/crates/nerva-cli --force --locked

build:
	cargo build

test:
	cargo test --workspace

# The public website (public-website/): serve it, rebuild on changes under tools/website and docs/rfcs|adr,
# and reload the browser. `make site PORT=9000` picks another port.
PORT ?= 8765
site:
	python3 tools/website/serve.py $(PORT)

# Quality benchmark (benchmark/QUALITY-PLAN.md): agents build, change and refactor the task board per lane x model.
# Run it from a plain terminal, not from inside an agent session (the agents need bypassPermissions, which a nested
# session does not get). It reinstalls `nerva` first so the Nerva lane uses this checkout. The agents run with all
# permissions allowed. Pick cells with: make quality LANES="nerva go python" MODELS="claude-haiku-5-5" RUNS=3
LANES ?= nerva go
MODELS ?= claude-haiku-5-5
RUNS ?= 1
AGENT ?= claude
quality: install
	benchmark/runner/quality-cells.sh "$(LANES)" "$(MODELS)" $(RUNS) $(AGENT)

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
# container and the mounted repository, and laptop settings do not apply. Needs Docker and a Claude login passed
# by environment: run `claude setup-token` once and export CLAUDE_CODE_OAUTH_TOKEN (or export ANTHROPIC_API_KEY).
# DeepSeek through opencode: export DEEPSEEK_API_KEY, then
#   make quality-docker AGENT=opencode MODELS="deepseek/deepseek-flash deepseek/deepseek-v4-pro"
# The image builds nerva from this checkout, so rebuild it (make quality-image) after language changes.
# Native architecture, whatever DOCKER_DEFAULT_PLATFORM says: emulation slows every agent build and test.
BENCH_PLATFORM ?= linux/$(shell uname -m | sed 's/x86_64/amd64/;s/aarch64/arm64/')
quality-image:
	docker build --platform $(BENCH_PLATFORM) -f benchmark/docker/Dockerfile -t nerva-bench .

quality-docker: quality-image
	@if [ "$(AGENT)" = opencode ] && [ -z "$$DEEPSEEK_API_KEY" ]; then echo "export DEEPSEEK_API_KEY first"; exit 1; fi
	@if [ "$(AGENT)" = claude ] && [ -z "$$CLAUDE_CODE_OAUTH_TOKEN$$ANTHROPIC_API_KEY" ]; then echo "export CLAUDE_CODE_OAUTH_TOKEN (claude setup-token) or ANTHROPIC_API_KEY first"; exit 1; fi
	docker run --rm --platform $(BENCH_PLATFORM) -v "$(CURDIR)":/repo -e CLAUDE_CODE_OAUTH_TOKEN -e ANTHROPIC_API_KEY -e DEEPSEEK_API_KEY nerva-bench \
		/repo/benchmark/runner/quality-cells.sh "$(LANES)" "$(MODELS)" $(RUNS) $(AGENT)
