#!/usr/bin/env bash
# Construit dans images/out les fichiers nécessaires pour démarrer une machine.
# Ne demande pas les droits root. Dépendances : bwrap, cargo, curl, mkfs.ext4.
set -euo pipefail

FIRECRACKER_VERSION=v1.19.0
FIRECRACKER_SHA256=400ed33374acad0ab938d0462bfcc4b86a972ea0ae36c8caaab2cf9dc9df5d4a
KERNEL_KEY=firecracker-ci/20261223-b7cee793f541-0/x86_64/vmlinux-6.18.65
KERNEL_SHA256=bb7efee17a28f5b360fc7e60f25e5cc74b0cf12106e6aee05e9b6193b9028569
ALPINE_VERSION=3.25.1
ALPINE_SHA256=b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53
TARGET=x86_64-unknown-linux-gnu

if [[ $(uname -m) != x86_64 ]]; then
  echo "Seul x86_64 est pris en charge pour l'instant." >&2
  exit 1
fi

repository=$(cd "$(dirname "$0")/.." && pwd)
out=$repository/images/out
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$out"

fetch() { # url somme destination
  curl --fail --silent --show-error --location --output "$3" "$1"
  echo "$2  $3" | sha256sum --check --quiet
}

echo "==> Firecracker $FIRECRACKER_VERSION"
name=firecracker-$FIRECRACKER_VERSION-x86_64
fetch "https://github.com/firecracker-microvm/firecracker/releases/download/$FIRECRACKER_VERSION/$name.tgz" \
  "$FIRECRACKER_SHA256" "$work/firecracker.tgz"
tar -xzf "$work/firecracker.tgz" -C "$work"
install -m 755 "$work/release-$FIRECRACKER_VERSION-x86_64/$name" "$out/firecracker"

echo "==> Noyau invité"
fetch "https://s3.amazonaws.com/spec.ccfc.min/$KERNEL_KEY" "$KERNEL_SHA256" "$work/vmlinux"
install -m 644 "$work/vmlinux" "$out/vmlinux"

echo "==> oxyde-init"
# Lié statiquement : l'image Alpine ne contient pas la glibc.
RUSTFLAGS="-C target-feature=+crt-static" cargo build --quiet --locked --release \
  --manifest-path "$repository/Cargo.toml" --target-dir "$repository/target/guest" \
  --package oxyde-guest --bin oxyde-init --target "$TARGET"

echo "==> Système Alpine $ALPINE_VERSION avec Python"
root=$work/root
mkdir "$root"
fetch "https://dl-cdn.alpinelinux.org/alpine/v${ALPINE_VERSION%.*}/releases/x86_64/alpine-minirootfs-$ALPINE_VERSION-x86_64.tar.gz" \
  "$ALPINE_SHA256" "$work/alpine.tar.gz"
tar -xzf "$work/alpine.tar.gz" -C "$root"
# bwrap donne un faux root : apk peut installer, et les fichiers de l'image
# appartiendront à root. apk vérifie lui-même la signature des paquets.
bwrap --unshare-all --share-net --uid 0 --gid 0 --die-with-parent --clearenv \
  --setenv PATH /usr/sbin:/usr/bin:/sbin:/bin \
  --bind "$root" / --proc /proc --dev /dev --ro-bind /etc/resolv.conf /etc/resolv.conf \
  apk add --quiet --no-cache python3
install -m 755 "$repository/target/guest/$TARGET/release/oxyde-init" "$root/sbin/oxyde-init"
mkdir "$root/cgroup" "$root/work"

truncate --size 160M "$work/python.ext4"
bwrap --unshare-all --uid 0 --gid 0 --die-with-parent --dev-bind / / \
  mkfs.ext4 -q -O ^has_journal -m 0 -d "$root" "$work/python.ext4"
install -m 644 "$work/python.ext4" "$out/python.ext4"

echo "==> Prêt : $out"
