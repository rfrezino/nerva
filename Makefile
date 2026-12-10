.PHONY: install test build

# Rebuild and reinstall the `nerva` CLI (and the agent docs embedded in it) from this checkout.
# --locked is required: without it dependencies need a newer rustc.
install:
	cargo install --path language/crates/nerva-cli --force --locked

build:
	cargo build

test:
	cargo test --workspace
