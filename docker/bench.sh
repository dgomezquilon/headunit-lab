#!/bin/sh
# The container side of the lab.
#
#   docker/bench.sh up           build and start the lab, showing the demo dashboard
#   docker/bench.sh import DIR   make a container image of the unit unpacked in DIR by `hul unpack`
#   docker/bench.sh boot DIR     start that unit's interface; results go to DIR/logs
#   docker/bench.sh test         check everything end to end, with a made-up unit
#   docker/bench.sh down         stop it
#
# Containers share a volume with Unix sockets. None of them has a network once it runs.
set -eu
cd "$(dirname "$0")/.."

PLATFORM=linux/arm64
# Our images only exist here: never look for their names in a registry.
RUN="docker run --platform $PLATFORM --pull never"
MOUNTS="-v $PWD:/src:ro -v hul-build:/build -v hul-run:/run/hul"

# Every image of ours has this label, so that replaced ones can be found and deleted.
LABEL=headunit-lab
prune() { docker image prune -f --filter "label=$LABEL" >/dev/null; }

image() { docker build -q --label $LABEL --platform $PLATFORM -t "hul-$1" -f "docker/$1.Dockerfile" docker >/dev/null; }

build() {
    image host & host=$!
    image guest & guest=$!
    wait $host; wait $guest
    $RUN --rm $MOUNTS hul-host \
        cargo build --locked -q -p hul-gl-host -p hul-display-hub -p hul-display-client -p hul-ipc & host=$!
    # The driver names are links to one file, so that they share one connection and one state.
    $RUN --rm $MOUNTS hul-guest sh -ec '
        cargo build --locked -q -p hul-gl-shim -p hul-ipc-shim
        mkdir -p /build/driver && cd /build/driver
        cp /build/guest/debug/libhul_gl_shim.so /build/guest/debug/libhul_ipc_shim.so .
        ln -sf libhul_gl_shim.so libEGL_adreno.so
        ln -sf libhul_gl_shim.so libGLESv2_adreno.so
        gcc -std=gnu99 -Wall -Werror -O1 -o dashboard /src/tests/clients/dashboard.c \
            -L. -lEGL_adreno -lGLESv2_adreno -lpthread' & guest=$!
    wait $host; wait $guest
    prune
}

down() { docker rm -f hul-host hul-guest hul-unit hul-fake >/dev/null 2>&1 || true; }

guest() { $RUN --network none $MOUNTS -e LD_LIBRARY_PATH=/build/driver "$@"; }

up() { # SIZE
    down
    $RUN -d --name hul-host --network none $MOUNTS hul-host \
        hul-gl-host --size "$1" >/dev/null
    docker exec -d hul-host sh -c 'exec hul-ipc-log > /run/hul/ipc.log'
    for _ in $(seq 50); do
        docker logs hul-host 2>&1 | grep -q ready && docker exec hul-host test -S /run/hul/ipc.sock && return
        sleep 0.1
    done
    docker logs hul-host >&2
    exit 1
}

snap() { docker exec hul-host hul-snap "$@"; }

settings() { # DIR
    [ -f "$1/unit.env" ] || { echo "$1 is not complete; run: hul unpack PACKAGE $1" >&2; exit 1; }
    . "$1/unit.env"
    DIR=$(cd "$1" && pwd)
}

import() { # DIR
    settings "$1"
    docker volume create hul-unit-id >/dev/null
    # Make room: a unit takes several gigabytes, twice while it is being imported.
    docker rm -f hul-unit >/dev/null 2>&1 || true
    docker rmi hul-unit >/dev/null 2>&1 || true
    space=$($RUN --rm --network none -v "$DIR":/in:ro -v "$PWD/docker":/scripts:ro \
        hul-host sh /scripts/unit-space.sh)
    if [ "${space% *}" -lt "${space#* }" ]; then
        echo "Docker has ${space% *} MB free and this unit needs about ${space#* } MB." >&2
        echo "Raise the disk limit in Docker Desktop (Settings > Resources) or delete images." >&2
        exit 1
    fi
    # The image file is only read. The unit's GPU driver is replaced in the copy.
    $RUN --rm --network none -v "$DIR":/in:ro -v "$PWD/docker":/scripts:ro \
        -v hul-unit-id:/id -e HUL_DRIVERS="$HUL_DRIVERS" -e HUL_LAUNCHER="$HUL_LAUNCHER" \
        hul-host sh /scripts/unit-rootfs.sh | docker import --platform $PLATFORM --change "LABEL $LABEL=" - hul-unit >/dev/null
    echo "imported as the image hul-unit"
}

boot() { # DIR
    settings "$1"
    logs=$DIR/logs
    mkdir -p "$logs"
    up "$HUL_SIZE"
    launcher=$($RUN --rm --network none -v hul-unit-id:/id:ro hul-host cat /id/launcher)
    # Old C libraries count CPUs in this file, not in the container's limits.
    echo "0-$((HUL_CPUS - 1))" > "$logs/cpus-online"
    set --
    for path in $HUL_WRITABLE; do set -- "$@" --tmpfs "$path:exec"; done
    $RUN -d --name hul-unit --network none --read-only "$@" \
        --cap-drop ALL --cap-add DAC_OVERRIDE --security-opt no-new-privileges \
        --cpuset-cpus "0-$((HUL_CPUS - 1))" --memory 4g --pids-limit 4096 \
        -v "$logs/cpus-online":/sys/devices/system/cpu/online:ro \
        -v hul-build:/hul:ro -v hul-run:/run/hul \
        -e LD_PRELOAD=/hul/driver/libhul_ipc_shim.so -e XDG_RUNTIME_DIR=/run \
        hul-unit /bin/sh "$launcher" >/dev/null
    echo "started $launcher; waiting up to ${WAIT:=120} s for a picture"
    shown=0
    snap --timeout "$WAIT" /run/hul/unit.png & picture=$!
    # No point in waiting for a unit that has already stopped.
    while kill -0 $picture 2>/dev/null; do
        sleep 1
        [ "$(docker inspect -f '{{.State.Running}}' hul-unit)" = true ] || kill $picture 2>/dev/null || true
    done
    wait $picture || shown=$?
    docker logs hul-unit > "$logs/unit.log" 2>&1
    docker logs hul-host > "$logs/host.log" 2>&1
    docker cp -q hul-host:/run/hul/ipc.log "$logs/ipc.log"
    echo "state: $(docker inspect -f '{{.State.Status}}, exit code {{.State.ExitCode}}' hul-unit)"
    if [ $shown = 0 ]; then
        docker cp -q hul-host:/run/hul/unit.png "$logs/unit.png"
        echo "first picture: $logs/unit.png; open the screen with: just view"
    else
        echo "no picture yet; the last words of the unit:"
        tail -n 20 "$logs/unit.log"
    fi
    echo "logs in $logs"
    return $shown
}

test_graphics() {
    up 1560x700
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
}

# From a package with the layout of a real one, but made of Ubuntu and our own test program.
test_unit() {
    dir=$PWD/out/fake-unit
    rm -rf "$dir"
    mkdir -p "$dir"
    docker create --platform $PLATFORM --name hul-fake ubuntu:16.04 >/dev/null
    docker export hul-fake | $RUN --rm -i $MOUNTS -v "$dir":/out hul-host \
        sh /src/tests/fake-package.sh
    docker rm hul-fake >/dev/null
    hash=$(cargo run --locked -q -p hul-cli -- sha256 "$dir/package.zip")
    cargo run --locked -q -p hul-cli -- unpack "$dir/package.zip" "$dir/unit" --sha256 "$hash"
    import "$dir/unit"
    WAIT=20 boot "$dir/unit"
    grep -q 'open /dev/csr by dashboard' "$dir/unit/logs/ipc.log"
    grep -q '3 bytes 010203' "$dir/unit/logs/ipc.log"
    grep -q 'ioctl 0x1234' "$dir/unit/logs/ipc.log"
    snap --tap 900,350 /run/hul/unit.png
    docker exec hul-host cmp /run/hul/unit.png /run/hul/third.png
    echo "bench: a made-up unit goes from package to picture"
}

case ${1:-} in
up)
    build
    up 1560x700
    guest -d --name hul-guest hul-guest /build/driver/dashboard >/dev/null
    echo "Running. Open it with: just view"
    ;;
import) build; import "${2:?DIR}" ;;
boot) boot "${2:?DIR}" ;;
test)
    trap 'status=$?; [ $status = 0 ] || docker logs hul-host >&2; down; exit $status' EXIT
    build
    test_graphics
    test_unit
    ;;
down) down ;;
*)
    sed -n '2,11p' "$0" >&2
    exit 2
    ;;
esac
