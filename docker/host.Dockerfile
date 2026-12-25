# Runs hul-gl-host: a current Linux with Mesa's software OpenGL. Also builds our own programs and
# takes firmware images apart.
FROM rust:1-slim-bookworm
RUN apt-get update \
 && apt-get install -y --no-install-recommends libegl1 libgles2 libgl1-mesa-dri e2fsprogs unzip zip \
 && rm -rf /var/lib/apt/lists/*
ENV LIBGL_ALWAYS_SOFTWARE=1 CARGO_TARGET_DIR=/build/host CARGO_HOME=/build/cargo PATH=/build/host/debug:/usr/local/cargo/bin:$PATH
WORKDIR /src
