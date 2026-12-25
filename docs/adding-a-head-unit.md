# Adding a head unit

1. Copy the closest file in `profiles/` and add it to `BUILT_IN` in `crates/platform/src/lib.rs`.
   Set `status = "untested"`. Raise it only after seeing it work, and say how in the pull request.
2. Check that `hul identify <package name>` finds the new profile and no other.
3. If the package is laid out differently, add a module to `hul-firmware`. Test it with data made
   up for the test: never commit vendor files, not even small ones.
4. If the unit loads its GPU driver under other names, list them in `graphics.driver_names`. The
   shim itself does not change as long as the unit uses EGL and OpenGL ES.

`docker/bench.sh` still has the MOI3 driver names and C library version written in it. Reading them
from the profile is the first thing to do when a second platform arrives.

Units based on QNX rather than Linux need another kind of guest; the graphics and display crates
should still apply.
