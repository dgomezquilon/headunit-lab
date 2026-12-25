#!/bin/sh
# Runs inside hul-host with a root file system on stdin. Leaves /out/package.zip, an update
# package with the layout of a MOI3 one and none of its contents.
set -eu
mkdir -p /tmp/root /tmp/package/Meta /tmp/package/Data/CPU/21 /tmp/package/Data/HMI/Large/EU /tmp/hmi/hmi
tar -x -C /tmp/root --exclude 'dev/*' --exclude 'usr/share/*' --exclude 'var/lib/*'
libs=/tmp/root/lge/hmi/libs
mkdir -p "$libs" /tmp/root/data /tmp/root/persist /tmp/root/vw
echo "not a driver" | tee "$libs/libEGL_adreno.so" > "$libs/libGLESv2_adreno.so"
cat > /tmp/root/lge/hmi/runHMI.sh <<'END'
export LD_LIBRARY_PATH=/lge/hmi/libs
exec /vw/hmi/dashboard --unit
END
cp /build/driver/dashboard /tmp/hmi/hmi/
(cd /tmp/hmi && zip -qr /tmp/package/Data/HMI/Large/EU/OILarge_EU.zip .)

blocks=40960 # of 4 KiB
mkfs.ext4 -q -O ^has_journal -b 4096 -d /tmp/root /tmp/system.new.dat $blocks
printf '4\n%s\n0\n0\nnew 2,0,%s\n' $blocks $blocks > /tmp/system.transfer.list
cd /tmp && zip -q1 /tmp/package/Data/CPU/21/update.zip system.new.dat system.transfer.list
echo '{"Release":"MOI3_EU_VW_R0000L","MUVersion":"1985","Variant":"made up"}' > /tmp/package/Meta/main.mnf
cd /tmp/package && zip -qr1 /out/package.zip .
