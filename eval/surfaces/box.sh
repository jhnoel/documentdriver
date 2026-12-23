#!/bin/bash
# box.sh SURFACES ARM WORK runs the script on stdin, without a network, where only the arm's surface, WORK and the system are to be seen. It needs root.
surfaces=$(readlink -f "$1") arm=$2 work=$(readlink -f "$3")
exec unshare -m -p -n -i -u -f --propagation private bash -c '
arm=$1 work=$2 surfaces=$3 kind=${1%%-*}; r=/mnt
mount -t tmpfs none $r; cd $r; mkdir -p usr etc proc dev tmp work opt/node/bin opt/dd home
mount --rbind -o ro /usr usr; mount -o remount,bind,ro usr
for l in bin sbin lib lib64; do ln -s usr/$l $l; done
for m in usr/local/lib/python3.13/site-packages usr/lib/python3/dist-packages usr/src usr/local/share; do [ -d $m ] && mount -t tmpfs none $m; done
[ $kind = py ] && mount --bind $surfaces/$arm/site usr/local/lib/python3.13/site-packages; cp /etc/ld.so.cache etc/; echo "nobody:x:65534:65534::/work:/bin/bash" >etc/passwd; echo "nogroup:x:65534:" >etc/group
cp -rL /etc/alternatives etc/ 2>/dev/null
for d in null zero urandom random; do touch dev/$d; mount --bind /dev/$d dev/$d; done
ln -s /proc/self/fd dev/fd
touch opt/node/bin/node; mount --bind '"$(readlink -f "$(command -v node)")"' opt/node/bin/node
[ $kind = py ] || { mount --bind $surfaces/$arm opt/dd; mount -o remount,bind,ro opt/dd; }
chmod 1777 tmp; mount --bind $work work; mount --bind $work/../tmp tmp; mount -t proc proc proc
[ $kind = js ] && ln -s opt/dd/node_modules node_modules
exec chroot . /usr/bin/env -i PATH=/opt/dd/bin:/opt/node/bin:/usr/local/bin:/usr/bin:/bin HOME=/work LANG=C.UTF-8 PYTHONDONTWRITEBYTECODE=1 bash -c "cd /work; exec setpriv --reuid 65534 --regid 65534 --clear-groups --no-new-privs --bounding-set=-all bash -s"
' box "$arm" "$work" "$surfaces"
