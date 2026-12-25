#!/bin/sh
# Runs inside hul-host. Reads /in/system.img and /in/interface.zip and writes the unit's file
# system to stdout as a tar archive. Findings go to stderr and to /id.
set -eu
say() { echo "$*" >&2; }

mkdir /tmp/root /tmp/interface
cd /tmp/root
say "reading the system partition"
debugfs -R "rdump / /tmp/root" /in/system.img >&2 2>/tmp/debugfs.log
[ -e bin ] || { cat /tmp/debugfs.log >&2; say "that is not a Linux root file system"; exit 1; }

say "adding the interface"
unzip -q /in/interface.zip -d /tmp/interface
mkdir -p vw
# The archive may hold the contents of /, of /vw or of /vw/hmi.
if [ -d /tmp/interface/vw ]; then rm -rf vw && mv /tmp/interface/vw vw
elif [ -d /tmp/interface/hmi ]; then rm -rf vw && mv /tmp/interface vw
else rm -rf vw/hmi && mv /tmp/interface vw/hmi
fi

for name in $HUL_DRIVERS; do
    found=$(find . -xdev -name "$name")
    [ -n "$found" ] || say "warning: the unit has no $name"
    for file in $found; do
        rm "$file"
        ln -s /hul/driver/libhul_gl_shim.so "$file"
        say "replaced ${file#.}"
    done
done

launcher=$(find . -xdev -type f -name "$HUL_LAUNCHER" | head -n 1)
[ -n "$launcher" ] || { say "no $HUL_LAUNCHER in the unit"; exit 1; }
echo "${launcher#.}" > /id/launcher
say "launcher ${launcher#.}"
[ ! -e etc/os-release ] || sed -n 's/^PRETTY_NAME=/system /p' etc/os-release >&2
mkdir -p hul
tar -c .
