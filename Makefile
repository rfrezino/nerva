.PHONY: install test build site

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
