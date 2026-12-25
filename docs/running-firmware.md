# Running firmware

The lab has only run a made-up unit so far. This page describes what is ready for a real one; expect
the first attempts to stop early.

You need a package that you are allowed to use, about 10 GB free besides the package, as much again inside Docker, and Docker
running on an ARM64 machine.

```sh
just unit "/path/to/package.zip" SHA256
```

That runs three steps, which can be repeated on their own:

1. `hul unpack PACKAGE DIR --sha256 HASH` checks the file, reads its manifest, picks a profile and
   copies out the system partition and the interface. The package is only read. When several parts
   could be the right one, it lists them and asks for `--system` or `--interface`.
2. `docker/bench.sh import DIR` turns them into a local container image and replaces the GPU driver in
   that copy with the shim.
3. `docker/bench.sh boot DIR` starts the interface and waits for its first picture (`WAIT=300` for
   longer). It leaves `unit.log`, `ipc.log`, `host.log` and, with luck, `unit.png` in `DIR/logs`.

`.7z` packages have to be unpacked first; give the folder instead of the file.

## What the unit can do

It runs as a container with no network, a read-only system, no capabilities except reading its own
files, and memory instead of storage for the directories it writes to. It cannot reach your files,
other than its own log folder's CPU list.

## What is missing

The unit's programs talk to each other through `/dev/csr` and `/dev/css`, two devices of a kernel
driver with no public description. `hul-ipc-shim` gives them a socket, and `hul-ipc-log` records what
they send, but nothing answers yet. An interface that waits for those answers will stay on its loading
screen or draw nothing. `ipc.log` is the starting point for going further.

Never publish the files in `DIR`: they contain the vendor's software.
