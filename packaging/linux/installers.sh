#!/usr/bin/env bash
# Create Debian packages and Type 2 AppImages from the verified portable builds.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
case "${1:-}" in
  arm64) debarch=arm64; rt=aarch64; sha=9a72a744d221576c9347ec074243acc5c3c7568896b12714e0e82e9f0bf47900 ;;
  x86_64) debarch=amd64; rt=x86_64; sha=617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46 ;;
  *) echo 'Expected arm64 or x86_64' >&2; exit 2;;
esac
runtime="${2:?Pass the directory containing the AppImage runtimes}/runtime-$rt"
echo "$sha  $runtime" | sha256sum -c -
base="MahiStudio-$version-linux-$1"
(cd dist && sha256sum -c "$base.tar.gz.sha256")
work=$(mktemp -d)
trap 'find "$work" -depth -delete' EXIT
tar -C "$work" -xzf "dist/$base.tar.gz"
source_dir="$work/$base"
root="$work/package"
install -d "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/doc/mahistudio"
cp -r "$source_dir/share/." "$root/usr/share/"
for program in mahistudio mstudio mahistudiod; do
    install -m755 "$source_dir/bin/$program" "$root/usr/bin/$program"
done
install -m644 "$source_dir"/{providers.md,LICENSE-LobeHub,LICENSE-models.dev,crew.toml,line-edit.toml} "$root/usr/share/doc/mahistudio/"
install -m644 packaging/README.md "$root/usr/share/doc/mahistudio/README.md"
cat >"$root/DEBIAN/control" <<EOF
Package: mahistudio
Version: $version
Section: devel
Priority: optional
Architecture: $debarch
Maintainer: MahiStudio
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libdbus-1-3, libssl3 | libssl3t64, zlib1g, libxkbcommon0, libx11-6, libx11-xcb1, libxcb1, libxi6, libxcursor1, libxrandr2, libwayland-client0
Recommends: bubblewrap, gnome-keyring | org.freedesktop.secrets
Suggests: ffmpeg
Description: MahiStudio desktop, command line client and local queue worker
 Native Rust workspace for local models, chat and collaborative code review.
EOF
(cd "$root" && find usr -type f -print0 | LC_ALL=C sort -z | xargs -0 md5sum >DEBIAN/md5sums)
dpkg-deb --root-owner-group -Zgzip -z5 --build "$root" "$work/app.deb"
dpkg-deb -R "$work/app.deb" "$work/test-deb"
(cd "$work/test-deb" && md5sum --quiet -c DEBIAN/md5sums)
mv "$work/app.deb" "dist/${base}.deb"

app="$work/AppDir"
mkdir "$app"
mv "$root/usr" "$app/usr"
cp "$app/usr/share/applications/mahistudio.desktop" "$app/"
cp "$app/usr/share/icons/hicolor/256x256/apps/mahistudio.png" "$app/"
ln -s mahistudio.png "$app/.DirIcon"
ln -s usr/bin/mahistudio "$app/AppRun"
offset=$(stat -c %s "$runtime")
mksquashfs "$app" "$work/filesystem.squashfs" -noappend -all-root -processors 2 -comp gzip -no-progress
cat "$runtime" "$work/filesystem.squashfs" > "$work/app.AppImage"
cmp -n "$offset" "$runtime" "$work/app.AppImage"
unsquashfs -processors 2 -no-progress -offset "$offset" -dest "$work/test-app" "$work/app.AppImage"
for f in mahistudio mstudio mahistudiod; do
    cmp "$work/test-app/usr/bin/$f" "$source_dir/bin/$f"
    cmp "$work/test-deb/usr/bin/$f" "$source_dir/bin/$f"
done
test -x "$work/test-app/AppRun"
chmod 755 "$work/app.AppImage"
mv "$work/app.AppImage" "dist/$base.AppImage"
echo "Verified $base.AppImage and $base.deb"
