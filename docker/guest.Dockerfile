# Plays the head unit: the same C library generation (glibc 2.23) and no OpenGL of its own.
# The shim is built here too, so it cannot depend on anything newer.
FROM rust:1-slim-bookworm AS rust
FROM ubuntu:16.04
RUN apt-get update \
 && apt-get install -y --no-install-recommends gcc libc6-dev libegl1-mesa-dev libgles2-mesa-dev \
 && rm -rf /var/lib/apt/lists/*
COPY --from=rust /usr/local/rustup /usr/local/rustup
COPY --from=rust /usr/local/cargo/bin /usr/local/cargo/bin
COPY --from=rust /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
ENV RUSTUP_HOME=/usr/local/rustup CARGO_TARGET_DIR=/build/guest CARGO_HOME=/build/cargo-guest PATH=/usr/local/cargo/bin:$PATH
WORKDIR /src
