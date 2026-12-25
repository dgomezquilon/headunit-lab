# headunit-lab

[![CI](https://github.com/dgomezquilon/headunit-lab/actions/workflows/ci.yml/badge.svg)](https://github.com/dgomezquilon/headunit-lab/actions/workflows/ci.yml)

A bench for running car head unit software on a desk instead of in a car, written in Rust. The
first target is Volkswagen's MIB3 made by LG ("MOI3"). The host is a Mac with Apple Silicon: the
unit's programs are ARM64 too, so they need no CPU emulation.

**Status: early.** The graphics path works end to end with our own test program. No real head unit
software has been started yet.

| Step | State |
|---|---|
| Replace the unit's GPU driver, draw on the host, show it in a window, send touches back | works, tested in CI |
| Check a firmware package, unpack it and start its interface in a container | works with a made-up package, tested in CI; no real one tried |
| Record what the unit's programs say to each other | works, tested in CI |
| Answer them: stand-ins for the internal services and the car | not started |
| Instrument cluster video | not started |

## What this is not

- It contains no firmware and does not tell you where to get it. Bring files you may use.
- It does not bypass signatures, secure boot, activation or licensing.
- It never writes to a car or to a head unit. A change that works here is not proven safe there.
- It is not affiliated with or endorsed by Volkswagen, LG, Qualcomm or anyone else. Names are used
  only to say what the software is meant to work with.

## Try it

You need an ARM64 machine with Docker, [just](https://just.systems) and a recent stable Rust.

```sh
just demo    # build, start the lab, open its screen; click a tile
just down    # stop it
just bench   # the same, checked automatically; leaves out/dashboard.png
```

The first run downloads the container images and builds everything; later runs take seconds.

The `hul` tool works on its own:

```sh
cargo run -p hul-cli -- profiles
cargo run -p hul-cli -- identify MOI3_EU_VW_R1234L_MU1985
```

## Develop

```sh
just test      # only the crates your changes can break, compared with origin/main
just test-all  # everything
```

CI works the same way: a pull request tests the crates it touches and the crates that depend on
them, each in its own job. See [docs/testing.md](docs/testing.md).

- [docs/architecture.md](docs/architecture.md): the parts and why they are separate
- [docs/running-firmware.md](docs/running-firmware.md): using a package you have
- [docs/adding-a-head-unit.md](docs/adding-a-head-unit.md): supporting other firmware

## Credits

- [lipedesign/mib3-moi3-lg-research](https://github.com/lipedesign/mib3-moi3-lg-research) (CC BY 4.0)
  documents how these units are built. The platform facts used here come from those notes.
- `spec/gles32.spec` is derived from the Khronos
  [OpenGL registry](https://github.com/KhronosGroup/OpenGL-Registry) (`gl.xml`, Apache-2.0).

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
