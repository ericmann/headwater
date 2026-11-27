# Multi-stage build: one image holding every binary. Builds with no host toolchain.
# The builder tag is the version pinned in rust-toolchain.toml.
FROM rust:1.99.1-bookworm AS builder
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# The scenario settings are compiled into hw demo.
COPY deploy/scenarios deploy/scenarios
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked \
    && mkdir -p /out \
    && for bin in hw hw-sequencer hw-participant hw-adversary hw-bench; do cp "target/release/$bin" /out/; done

FROM debian:stable-slim
RUN useradd --system --create-home --uid 10001 headwater \
    && mkdir -p /data /governance /escrow /work/out \
    && chown -R headwater /data /governance /escrow /work
COPY --from=builder /out/ /usr/local/bin/
USER headwater
WORKDIR /work
