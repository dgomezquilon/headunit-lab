# Testing

`cargo xtask affected --base REF` prints the crates that a change can break:

1. crates with changed files, including inputs kept elsewhere (`spec/`, `profiles/`);
2. crates that use a dependency whose entry in `Cargo.lock` changed;
3. every workspace crate that depends on one of those.

Changing the workspace manifest or the CI workflow selects everything. Changing documentation
selects nothing. The rules live in `crates/xtask/src/affected.rs`, and `just test` and CI both use
them, so they cannot disagree.

| Change | Runs |
|---|---|
| `crates/viewer/` | the viewer, on macOS |
| `profiles/*.toml` | `hul-platform`, `hul-cli`, the container check |
| `crates/display-proto/` | the display crates, the GL host, the viewer, the container check |
| `docs/` | formatting check only |

## In CI

`plan` computes the list, `test` starts one job per crate with its own build cache, and `bench` runs
the container check only when something it uses is affected. `ci` is the single check to
require on a branch.

## The container check

`docker/bench.sh test` starts the host, then runs `tests/clients/dashboard.c`. It is linked against
the vendor's driver names inside a glibc 2.23 system, like the unit's own software. It compares
pixels, error codes and context sharing, then taps the screen through the display socket and checks
that the picture changes.

Then it builds a package with the layout of a real one, made of Ubuntu and that same program, and takes
it through `hul unpack`, `import` and `boot` (`tests/fake-package.sh`). This covers the lab's own steps;
it says nothing about whether real firmware starts.
