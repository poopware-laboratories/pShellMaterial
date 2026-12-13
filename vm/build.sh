#!/bin/bash
# Builds the Arch Linux ARM disk for ./start. Run it as root on an arm64 Linux with
# arch-install-scripts, gdisk, dosfstools, libarchive-tools, gnupg and qemu-utils:
#   build.sh PROJECT_FOLDER WORK_FOLDER [TIMEZONE [MIRROR]]        a mirror such as fl.us or de3
# WORK_FOLDER holds ArchLinuxARM-aarch64-latest.tar.gz and its .sig; the disk ends up there too.
set -euo pipefail
project=$(realpath "$1") work=$(realpath "$2") zone=${3:-UTC} mirror=${4:-}
root=$work/root tar=$work/ArchLinuxARM-aarch64-latest.tar.gz

# The release must be signed by the Arch Linux ARM build system.
export GNUPGHOME=$work/gnupg; install -d -m700 "$GNUPGHOME"
key=68B3537F39A313B3E574D06777193F152BDBE6A6
gpg --batch --keyserver hkps://keyserver.ubuntu.com --recv-keys $key
gpg --batch --status-fd 1 --verify "$tar.sig" "$tar" 2>/dev/null | grep -q "VALIDSIG $key"
echo "== signature is good"

rm -f "$work/arch.img"; truncate -s 16G "$work/arch.img"
sgdisk -n1:0:+768M -t1:ef00 -n2:0:0 -t2:8305 "$work/arch.img" >/dev/null
# One loop device per partition, by offset: not every kernel lists partitions inside a loop device.
part() { losetup -f --show -o $(($1 * 512)) --sizelimit $((($2 - $1 + 1) * 512)) "$work/arch.img"; }
span() { sgdisk -i "$1" "$work/arch.img" | awk '/First sector/ {a=$3} /Last sector/ {print a, $3}'; }
# shellcheck disable=SC2046
boot=$(part $(span 1)) main=$(part $(span 2))
trap 'umount -R "$root" 2>/dev/null || true; losetup -d "$boot" "$main" 2>/dev/null || true' EXIT
mkfs.vfat -F32 -n ARCHBOOT "$boot" >/dev/null; mkfs.ext4 -q -L archroot "$main"
mkdir -p "$root"; mount "$main" "$root"
bsdtar -xpf "$tar" -C "$root"
mv "$root/boot" "$root/boot.old"; mkdir "$root/boot"; mount "$boot" "$root/boot"
cp -r --no-preserve=ownership "$root"/boot.old/. "$root/boot/"; rm -rf "$root/boot.old"
rm -f "$root/etc/resolv.conf"; cp -L /etc/resolv.conf "$root/etc/resolv.conf"

mkdir -p "$work/cache"; mount --bind "$work/cache" "$root/var/cache/pacman/pkg"      # keeps downloads for the next build
install -d "$root/root/pkg"
"$project/packaging/source.sh" "$root/root/pkg"; install -m644 "$project/packaging/arch/PKGBUILD" "$root/root/pkg/"
install -Dm600 "$project/vm/id_ed25519.pub" "$root/root/key.pub"
[ -d "$work/terminal" ] && cp -r "$work/terminal" "$root/root/terminal"
sed -i 's/^#\?ParallelDownloads.*/ParallelDownloads = 8/; s/^CheckSpace/#CheckSpace/; s/^#\?DisableSandbox$/DisableSandbox/' "$root/etc/pacman.conf"

cat > "$root/root/setup.sh" <<'IN'
set -euo pipefail
pacman-key --init; pacman-key --populate archlinuxarm
# A virtual machine needs neither every driver's firmware nor hardware detected from the build machine.
pacman -Rdd --noconfirm $(pacman -Qq | grep '^linux-firmware')
sed -i 's/^#\?IgnorePkg.*/IgnorePkg = linux-firmware linux-aarch64/; s/^\[options\]/&\nDisableDownloadTimeout/' /etc/pacman.conf
[ -z "$MIRROR" ] || sed -i "1i Server = http://$MIRROR.mirror.archlinuxarm.org/\$arch/\$repo" /etc/pacman.d/mirrorlist
# Mirrors stall now and then; what was downloaded is kept.
get() { for _ in 1 2 3 4 5 6; do timeout 900 pacman "$@" && return; rm -f /var/lib/pacman/db.lck; done; return 1; }
mkdir -p /etc/mkinitcpio.conf.d
cat > /etc/mkinitcpio.conf.d/vm.conf <<'X'
MODULES=(virtio_pci virtio_blk virtio_gpu virtio_input)
HOOKS=(base systemd modconf kms keyboard block filesystems fsck)
X
get -Syu --noconfirm; get -S --noconfirm linux-aarch64      # later updates leave it alone: QEMU starts the copy made below
get -S --noconfirm --needed --assume-installed linux-firmware pyside6 qt6-base qt6-declarative qt6-wayland qt6-virtualkeyboard qt6-svg qt6ct \
  python-dbus python-gobject networkmanager modemmanager greetd fprintd bluez bluez-utils sudo openssh \
  mesa noto-fonts noto-fonts-emoji ttf-dejavu inter-font hicolor-icon-theme adwaita-icon-theme archlinux-wallpaper \
  pipewire pipewire-pulse wireplumber gtk3 gtk4 libadwaita firefox gnome-calculator mousepad make nano less fastfetch
mkinitcpio -P
cat > /etc/fstab <<'X'
LABEL=archroot / ext4 defaults,noatime 0 1
LABEL=ARCHBOOT /boot vfat defaults,umask=0077 0 2
X
# Firefox's phone layout, from postmarketOS. Arch has it only in the AUR.
(cd /tmp; v=4.6.0
 curl -fsSL "https://gitlab.postmarketos.org/postmarketOS/mobile-config-firefox/-/archive/$v/mobile-config-firefox-$v.tar.gz" -o m.tgz
 echo "3bf2f2db0de74a0e4a5a38c22128788799ba5ad3e5deed167a4b37b13cd05795  m.tgz" | sha256sum -c --quiet
 tar xzf m.tgz; make -s -C "mobile-config-firefox-$v" install >/dev/null; rm -rf m.tgz "mobile-config-firefox-$v")
echo pshellmaterial > /etc/hostname
ln -sf "/usr/share/zoneinfo/$ZONE" /etc/localtime
echo 'en_GB.UTF-8 UTF-8' >> /etc/locale.gen; echo 'en_US.UTF-8 UTF-8' >> /etc/locale.gen; locale-gen
echo LANG=en_GB.UTF-8 > /etc/locale.conf

userdel -r alarm 2>/dev/null || true; passwd -l root
useradd -m -G wheel,video,input phone
echo phone:phone | chpasswd          # a test account in a machine only this computer can reach
echo '%wheel ALL=(ALL:ALL) NOPASSWD: ALL' > /etc/sudoers.d/wheel; chmod 440 /etc/sudoers.d/wheel
install -d -m700 -o phone -g phone /home/phone/.ssh
install -m600 -o phone -g phone /root/key.pub /home/phone/.ssh/authorized_keys
printf 'PasswordAuthentication no\nPermitRootLogin no\n' > /etc/ssh/sshd_config.d/10-keys.conf

# The shell comes from its own Arch package.
get -S --noconfirm --needed fakeroot debugedit binutils
useradd -m builder; cp /root/pkg/* /home/builder/; chown -R builder /home/builder
su builder -c 'cd && makepkg -d'
pacman -U --noconfirm /home/builder/pshellmaterial-*.pkg.tar.*; userdel -r builder 2>/dev/null; rm -rf /root/pkg
install -m644 /usr/share/doc/pshellmaterial/greetd.toml /etc/greetd/config.toml
cat >> /etc/greetd/config.toml <<'X'

# Straight into the shell after starting; logging out shows the login screen.
[initial_session]
command = "pshellmaterial-session"
user = "phone"
X
usermod -aG video,input greeter; install -d -o greeter -g greeter /var/lib/pshellmaterial-greeter
echo PSHELLMATERIAL_SCALE=1 >> /etc/environment
if [ -d /root/terminal ]; then
  install -d -o phone -g phone /home/phone/.local /home/phone/.local/share
  cp -r /root/terminal /home/phone/.local/share/pshellmaterial; chown -R phone:phone /home/phone/.local
  su phone -c 'cd /usr/share/pshellmaterial && python3 -B -c "
from pshellmaterial.terminal import Terminal
t = Terminal(); t._switch(t._versions()[-1]); print(\"terminal\", t.installed())"'
fi
systemctl disable systemd-networkd systemd-networkd-wait-online 2>/dev/null || true
systemctl enable NetworkManager ModemManager bluetooth greetd sshd systemd-resolved
systemctl set-default graphical.target
rm -rf /root/setup.sh /root/key.pub /root/terminal
IN
arch-chroot "$root" env ZONE="$zone" MIRROR="$mirror" bash /root/setup.sh
ln -sf /run/systemd/resolve/stub-resolv.conf "$root/etc/resolv.conf"
# gpg keeps its agent running, which would hold the disk.
fuser -k "$root" 2>/dev/null || true
pkill -f "$root" 2>/dev/null || true; sleep 1
cp "$root/boot/Image" "$root/boot/initramfs-linux.img" "$work/"; chmod 644 "$work/Image" "$work/initramfs-linux.img"
fstrim "$root"; sync; umount -R "$root"; losetup -d "$boot" "$main"; trap - EXIT
qemu-img convert -O qcow2 -c "$work/arch.img" "$work/arch.qcow2"; rm "$work/arch.img"
ls -lh "$work/arch.qcow2"
echo "== done"
