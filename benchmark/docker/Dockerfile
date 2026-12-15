# The benchmark sandbox: the agents being measured run here with all permissions, so they can only touch this
# container and the repository mounted at /repo. Build context is the repository root (make quality-image).
# Holds the toolchains every lane needs (nerva built from this checkout, Go, Python) and the Claude CLI.
FROM rust:1-bookworm AS nerva
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY language ./language
# nerva embeds its agent docs (`nerva docs`)
COPY docs/agent ./docs/agent
RUN cargo build --release --locked -p nerva-cli

FROM golang:1.27-bookworm AS go

FROM node:22-bookworm
# Pinned to the CLI version the laptop runs, so lanes and runs compare like for like. Override with --build-arg.
ARG CLAUDE_CODE_VERSION=2.1.335
RUN apt-get update && apt-get install -y --no-install-recommends python3 ca-certificates && rm -rf /var/lib/apt/lists/* \
    && npm install -g @anthropic-ai/claude-code@${CLAUDE_CODE_VERSION}
COPY --from=go /usr/local/go /usr/local/go
COPY --from=nerva /src/target/release/nerva /usr/local/bin/nerva
ENV PATH=/usr/local/go/bin:/home/node/go/bin:$PATH
# Not root: the CLI refuses to skip permission checks as root, and the agents should not own the image either.
USER node
WORKDIR /repo
