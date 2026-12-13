#!/usr/bin/env bash
# Prepare static hosting files from a trusted, extracted Linux bundle.
set -euo pipefail
if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo 'Usage: sign-feed.sh EXTRACTED_BUNDLE NEW_OUTPUT_DIR [RELEASE_NOTES]' >&2
    exit 2
fi
bin=$(realpath "$1/bin")
target=
for name in mahistudio mstudio mahistudiod; do
    case "$(od -An -j18 -N2 -tx1 "$bin/$name" | tr -d ' ')" in
        3e00) arch=linux-x86_64; channel=stable ;;
        b700) arch=linux-aarch64; channel=stable-arm64 ;;
        *) echo 'Unsupported executable architecture' >&2; exit 1 ;;
    esac
    [[ "$(od -An -N6 -tx1 "$bin/$name" | tr -d ' ')" == 7f454c460201 && (-z "$target" || "$target" == "$arch") ]] || exit 1
    target=$arch
done
version=$(basename "$bin")
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Unknown version"; exit 1; }
here=$(dirname "$(realpath "$0")")
dest=$2
mkdir "$dest"
mkdir -p "$dest/$version/$target"
for name in mahistudio mstudio mahistudiod; do
    install -m644 "$bin/$name" "$dest/$version/$target/$name"
done
python3 - "$dest" "$version" "${3:-}" "$target" "$channel" <<'PY'
from pathlib import Path
import hashlib, json, sys
dest, version, notes, target, channel = sys.argv[1:]
assert len(notes.encode()) <= 2048
manifest = dict(channel='mahistudio-stable-v1', version=version, target=target, notes=notes, files={})
for f in sorted((Path(dest)/version/manifest['target']).iterdir()):
    with f.open('rb') as data:
        manifest['files'][f.name] = dict(bytes=f.stat().st_size,sha256=hashlib.file_digest(data,'sha256').hexdigest())
(Path(dest)/f'{channel}.json').write_bytes(json.dumps(manifest,ensure_ascii=False).encode())
PY
"$here/../sign-manifest.sh" "$dest/$channel"
