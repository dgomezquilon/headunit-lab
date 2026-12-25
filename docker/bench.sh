#!/bin/sh
# The container side of the lab.
#
#   docker/bench.sh up      build and start the lab, showing the demo dashboard
#   docker/bench.sh test    build and run the end-to-end checks
#   docker/bench.sh down    stop it
#
# Two containers share a volume with Unix sockets. Neither has a network once it runs.
set -eu
cd "$(dirname "$0")/.."

SIZE=${SIZE:-1560x700}
PLATFORM=linux/arm64
MOUNTS="-v $PWD:/src:ro -v hul-build:/build -v hul-run:/run/hul"

image() { docker build -q --platform $PLATFORM -t "hul-$1" -f "docker/$1.Dockerfile" docker >/dev/null; }

build() {
    image host & host=$!
    image guest & guest=$!
    wait $host; wait $guest
    docker run --rm --platform $PLATFORM $MOUNTS hul-host \
        cargo build --locked -q -p hul-gl-host -p hul-display-hub -p hul-display-client & host=$!
    # The driver names are links to one file, so that they share one connection and one state.
    docker run --rm --platform $PLATFORM $MOUNTS hul-guest sh -ec '
        cargo build --locked -q -p hul-gl-shim
        mkdir -p /build/driver && cd /build/driver
        cp /build/guest/debug/libhul_gl_shim.so .
        ln -sf libhul_gl_shim.so libEGL_adreno.so
        ln -sf libhul_gl_shim.so libGLESv2_adreno.so
        gcc -std=gnu99 -Wall -Werror -O1 -o dashboard /src/tests/clients/dashboard.c \
            -L. -lEGL_adreno -lGLESv2_adreno -lpthread' & guest=$!
    wait $host; wait $guest
}

down() { docker rm -f hul-host hul-guest >/dev/null 2>&1 || true; }

guest() { docker run --platform $PLATFORM --network none $MOUNTS -e LD_LIBRARY_PATH=/build/driver "$@"; }

up() {
    down
    docker run -d --name hul-host --platform $PLATFORM --network none $MOUNTS hul-host \
        hul-gl-host --size "$SIZE" >/dev/null
    for _ in $(seq 50); do
        docker logs hul-host 2>&1 | grep -q ready && return
        sleep 0.1
    done
    docker logs hul-host >&2
    exit 1
}

snap() { docker exec hul-host hul-snap "$@"; }

case ${1:-} in
up)
    build
    up
    guest -d --name hul-guest hul-guest /build/driver/dashboard >/dev/null
    echo "Running. Open it with: just view"
    ;;
test)
    build
    trap 'status=$?; [ $status = 0 ] || docker logs hul-host >&2; down; exit $status' EXIT
    up
    guest --rm hul-guest /build/driver/dashboard --check
    guest -d --name hul-guest hul-guest /build/driver/dashboard >/dev/null
    # Tapping the third tile must change the picture; tapping the first one must restore it.
    sleep 0.5
    snap --tap 900,350 /run/hul/third.png
    snap --tap 100,350 /run/hul/first.png
    snap --tap 900,350 /run/hul/again.png
    docker exec hul-host sh -ec 'cd /run/hul; ! cmp -s first.png third.png; cmp third.png again.png'
    mkdir -p out
    docker cp -q hul-host:/run/hul/third.png out/dashboard.png
    echo "bench: touch and display work end to end (see out/dashboard.png)"
    ;;
down) down ;;
*)
    sed -n '2,8p' "$0" >&2
    exit 2
    ;;
esac
