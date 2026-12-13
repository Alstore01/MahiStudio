#!/usr/bin/env bash
# Build a static site from the complete, trusted desktop release directory.
set -euo pipefail
[[ $# -eq 2 && -d "$1" ]] || { echo "Usage: $0 RELEASE_DIRECTORY NEW_SITE_DIRECTORY" >&2; exit 2; }
source_dir=$(realpath "$1")
dest=$(realpath -m "$2")
[[ ! -e "$dest" ]] || { echo "Output already exists: $dest" >&2; exit 1; }
cd "$(dirname "$0")/.."
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml", "rb"))["workspace"]["package"]["version"])')
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
stage=$(mktemp -d "$(dirname "$dest")/.website.XXXXXXXX")
trap 'find "$stage" -depth -delete' EXIT
site="$stage/site"
mkdir -p "$site"/{download,updates,art/icons/{studio,providers}}
install -m644 assets/icons/index.html "$site/art/icons/"
install -m644 assets/icons/providers/{*.svg,*.jpg,LICENSE-LobeHub,README.md} "$site/art/icons/providers/"
install -m644 assets/icons/studio/*.svg "$site/art/icons/studio/"
install -m644 assets/icons/png/128.png "$site/art/mark.png"
install -m644 assets/icons/png/512.png "$site/art/mascot.png"
install -m644 docs/{desktop,compact,accounts,api-keys,quota,model,agen,skill,warna,skill-list,bahasa}.png "$site/art/"
install -m644 website/studio.css website/studio.js website/language.css "$site/"
sed "s|@VERSION@|$version|g" website/template.html > "$site/index.html"
python3 website/catalog.py "$site/index.html"
python3 website/downloads.py "$source_dir" "$site" "$version"

python3 website/localize.py "$site"
# The live web server maps this URL to its own periodically updated aggregate.
printf '{}\n' > "$site/download-stats.json"

# Only extract the two verified, locally built Linux archives.
for cpu in x86_64 arm64; do
    mkdir "$stage/$cpu"
    tar -xzf "$site/download/MahiStudio-$version-linux-$cpu.tar.gz" -C "$stage/$cpu" --strip-components=1
    [[ $(readlink "$stage/$cpu/bin") == "versions/$version" ]]
    packaging/linux/sign-feed.sh "$stage/$cpu" "$stage/feed-$cpu" "${MAHISTUDIO_RELEASE_NOTES:-MahiStudio $version untuk Linux $cpu.}"
    cp -r "$stage/feed-$cpu/." "$site/updates/"
done
python3 website/desktop-feeds.py "$site" "$version"
for channel in stable stable-arm64 stable-windows-{arm64,x86_64} stable-macos-{arm64,x86_64,universal}; do
    test -s "$site/updates/$channel.sig"
done
mv -T "$site" "$dest"
echo "$dest"
