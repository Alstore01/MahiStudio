#!/usr/bin/env bash
# Use an already signed .app. Build on Linux with hfsprogs + libdmg-hfsplus.
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in arm64|x86_64|universal) cpu=$1;; *) echo 'Expected arm64, x86_64 or universal' >&2; exit 2;; esac
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
base="MahiStudio-$version-macos-$cpu"
work=$(mktemp -d)
trap 'find "$work" -depth -delete' EXIT
unzip -q "dist/$base.zip" -d "$work/bundle"
app=MahiStudio.app
size=$(du -sb "$work/bundle" | cut -f1)
raw="$work/volume.hfs"
truncate -s $(( (size/1048576+38)*1048576 )) "$raw"
mkfs.hfsplus -v MahiStudio "$raw"
hfsplus "$raw" addall "$work/bundle" /
hfsplus "$raw" symlink /Applications /Applications
for bin in mahistudio mahistudiod mstudio; do
    hfsplus "$raw" chmod 755 "/$app/Contents/MacOS/$bin"
done
fsck.hfsplus -fn "$raw"
dmg build "$raw" "$work/installer.dmg"
dmg extract "$work/installer.dmg" "$work/check.hfs"
fsck.hfsplus -fn "$work/check.hfs"
# Check every regular file after compression, including the app signature.
while IFS= read -r -d '' file;do
    relative=${file#"$work/bundle/"}
    hfsplus "$work/check.hfs" extract "/$relative" "$work/check-file"
    cmp "$file" "$work/check-file"
done < <(find "$work/bundle" -type f -print0)
mv "$work/installer.dmg" "dist/$base.dmg"
echo "Verified $base.dmg"
