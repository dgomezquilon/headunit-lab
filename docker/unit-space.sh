#!/bin/sh
# Runs inside hul-host. Prints the free space and the space an import takes, both in MB.
set -eu
free=$(df -m --output=avail / | tail -n 1)
used=$(dumpe2fs -h /in/system.img 2>/dev/null | awk -F: '
    /^Block count/ { total = $2 } /^Free blocks/ { free = $2 } /^Block size/ { size = $2 }
    END { print int((total - free) * size / 1048576) }')
interface=$(unzip -l /in/interface.zip | awk 'END { print int($1 / 1048576) }')
# Everything exists twice for a moment: unpacked, and in the new image.
echo "$((free)) $(((used + interface) * 2))"
