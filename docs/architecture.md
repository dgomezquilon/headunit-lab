# Architecture

```
 guest container                    host container                       desktop
 (looks like the unit)              (current Linux, Mesa)

 unit software
   | OpenGL ES / EGL calls
 hul-gl-shim  ----- gl.sock ---->  hul-gl-host
 (named like the GPU driver)         | finished frames
                                   hul-display-hub  -- display.sock -->  hul-viewer
 touch stand-in  <-- input.sock --   |            <-- touches, keys --   hul-snap
```

The guest has no GPU and an old C library. The shim takes the place of the vendor's driver and
forwards each call; the host runs it on an ordinary OpenGL driver. Neither container has a network.
The viewer connects through `docker exec` and `hul-relay`, which joins a socket to stdin/stdout.

## Crates

| Crate | Does | Depends on |
|---|---|---|
| `hul-wire` | framing and encoding of messages | |
| `hul-gl-proto` | numbers of the OpenGL calls, sizes of their arguments | |
| `hul-gl-codegen` | writes the forwarding code from `spec/gles32.spec` | |
| `hul-gl-shim` | the fake driver (`cdylib`) | wire, gl-proto |
| `hul-gl-host` | runs the calls, publishes frames | wire, gl-proto, display-hub |
| `hul-display-proto` | frame and input messages | wire |
| `hul-display-hub` | keeps the latest frame, serves viewers | display-proto |
| `hul-display-client` | viewer side without a window, `hul-snap` | display-proto |
| `hul-viewer` | the window | display-client, display-proto |
| `hul-platform` | head unit profiles | |
| `hul-firmware` | packages, manifests, hashes, partition images | |
| `hul-ipc` | names and sockets of the IPC devices, `hul-ipc-log` | |
| `hul-ipc-shim` | gives the unit a socket instead of its IPC devices (`cdylib`) | ipc |
| `hul-cli` | the `hul` command | platform, firmware |
| `hul-xtask` | finds the crates affected by a change | |

Graphics, display and firmware know nothing about each other or about a particular car. That keeps
rebuilds small and lets another head unit reuse them.

## Decisions

- **Forward calls instead of emulating a GPU.** The interface uses standard OpenGL ES, so its
  driver can be replaced at the library boundary.
- **Generated code is committed.** Reviews show what changes, and building needs no generator. A
  test fails when it is out of date.
- **One connection per client thread.** OpenGL state belongs to a thread; mirroring that on the
  host avoids tracking contexts by hand.
- **One library file, several names.** The driver's EGL and GLES names are links to the same file,
  so the loader maps it once and both halves share their state.
- **Calls without a result are not answered.** Only calls that return something wait for the host.
- **Built against glibc 2.23.** The shim is loaded by the unit's own programs, so it is built in a
  container of the same age. Everything else runs on a current system.
- **The unit is a container image.** Its own system partition becomes the root file system, so
  nothing needs to be mounted and no extra privileges are needed.
- **IPC devices become sockets.** Sockets that keep message boundaries work with the `read`, `write`
  and `poll` that programs already use; only opening them has to be intercepted.
- **A slow viewer skips frames.** Drawing never waits for a window.

## Known gaps

- Nothing answers on the IPC devices; see [running-firmware.md](running-firmware.md).
- There is no Wayland compositor. Only software that draws off-screen can be shown.
- 45 OpenGL ES 3.x functions are not forwarded; calling one prints its name once
  (`unsupported` in `spec/gles32.spec`).
- Contexts are always OpenGL ES 3, also when the program asks for 2.
- Rendering is in software.
