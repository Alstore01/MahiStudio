#!/usr/bin/env bash
# Bundle only prebuilt, native Linux binaries. Never run a packaged executable.
set -euo pipefail
umask 022
export LC_ALL=C

usage() {
    printf 'Usage: %s [--profile] dev|debug|release\n' "$0"
}

case "${1:-}" in
    -h|--help) usage; exit 0 ;;
    --profile) shift ;;
esac
if [[ $# -ne 1 || $(uname -s) != Linux ]]; then
    usage >&2
    exit 2
fi
case "$1" in
    dev|debug) profile=debug ;;
    release) profile=release ;;
    *) usage >&2; exit 2 ;;
esac

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
bin_dir="${CARGO_TARGET_DIR:-target}/$profile"
tools=(mahistudio mstudio mahistudiod)
for tool in "${tools[@]}"; do
    if [[ ! -f "$bin_dir/$tool" || ! -x "$bin_dir/$tool" ]]; then
        printf 'Missing executable: %s/%s. Build the three workspace binaries first.\n' "$bin_dir" "$tool" >&2
        exit 1
    fi
done
if command -v desktop-file-validate >/dev/null; then
    desktop-file-validate packaging/linux/mahistudio.desktop
fi

version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
name="MahiStudio-$version-linux-$(uname -m)-$profile"
mkdir -p dist
stage=$(mktemp -d "dist/.mahi-pack.XXXXXXXX")
trap 'find "$stage" -depth -delete' EXIT
bundle="$stage/$name"
icons="$bundle/share/icons/hicolor"
for tool in "${tools[@]}"; do
    install -Dm755 "$bin_dir/$tool" "$bundle/versions/$version/$tool"
done
ln -s "versions/$version" "$bundle/bin"
install -Dm644 packaging/linux/mahistudio.desktop "$bundle/share/applications/mahistudio.desktop"
install -Dm644 packaging/linux/README.md "$bundle/README.md"
install -Dm644 examples/crew.toml "$bundle/share/mahistudio/crew.toml"
install -Dm644 examples/line-edit.toml "$bundle/share/mahistudio/line-edit.toml"
install -Dm644 README.md "$bundle/share/mahistudio/README.md"
install -Dm644 website/README.md "$bundle/share/mahistudio/website/README.md"
install -Dm644 docs/{providers.md,LICENSE-models.dev} -t "$bundle/share/mahistudio/docs/"
for image in docs/{desktop,compact,accounts,quota,api-keys,login-codebuddy,login-antigravity,login-codex,tinjauan,riwayat,tim,warna,langganan,arsip,model,agen,pembaruan,skill,skill-list,mode,izin,konfirmasi}.png; do
    install -Dm644 "$image" "$bundle/share/mahistudio/$image"
done
install -Dm644 assets/icons/index.html "$bundle/share/mahistudio/assets/icons/index.html"
install -d "$bundle/share/mahistudio/assets/icons/studio"
install -d "$bundle/share/mahistudio/assets/icons/providers"
install -m644 assets/icons/providers/* "$bundle/share/mahistudio/assets/icons/providers/"
install -m644 assets/icons/studio/*.svg "$bundle/share/mahistudio/assets/icons/studio/"
for png in assets/icons/png/*.png; do
    size=${png##*/}
    size=${size%.png}
    [[ $size =~ ^[1-9][0-9]*$ ]] || { printf 'Invalid icon filename: %s\n' "$png" >&2; exit 1; }
    install -Dm644 "$png" "$icons/${size}x${size}/apps/mahistudio.png"
done

# Extract ELF metadata without executing the binaries or their dynamic loader.
for tool in "${tools[@]}"; do
    printf '[%s]\n' "$tool"
    readelf -d "$bundle/versions/$version/$tool" | sed -n 's/.*(NEEDED).*\[\([^]]*\)\].*/\1/p'
done > "$bundle/NEEDED.txt"

tar --sort=name --owner=0 --group=0 --numeric-owner -C "$stage" -cf - "$name" |
    gzip -n -1 > "$stage/bundle.tar.gz"
archive="dist/$name.tar.gz"
number=1
while [[ -e "$archive" || -L "$archive" ]]; do
    number=$((number + 1))
    archive="dist/$name-$number.tar.gz"
done
# Publish atomically without replacing an archive created by another process.
ln -T "$stage/bundle.tar.gz" "$archive"
printf '%s\n' "$archive"
