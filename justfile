# Test only what the working tree can break, compared with BASE.
test BASE="origin/main":
    #!/bin/sh
    set -eu
    crates=$(cargo xtask affected --base {{BASE}})
    [ -n "$crates" ] || { echo "nothing to test"; exit 0; }
    echo "testing: $crates"
    cargo clippy --quiet --locked --all-targets $crates -- -D warnings
    cargo test --quiet --locked $crates

# Test every crate.
test-all:
    cargo fmt --all --check
    cargo clippy --quiet --locked --workspace --all-targets -- -D warnings
    cargo test --quiet --locked --workspace

# End-to-end check in containers (needs Docker on an ARM64 machine).
bench:
    docker/bench.sh test

# Start the demo and open its screen in a window.
demo:
    docker/bench.sh up
    just view

# Window for a running lab.
view:
    cargo run --quiet --release -p hul-viewer -- docker exec -i hul-host hul-relay /run/hul/display.sock

down:
    docker/bench.sh down

# Regenerate the OpenGL forwarding code after editing spec/ or gl-codegen.
codegen:
    cargo run --quiet -p hul-gl-codegen
