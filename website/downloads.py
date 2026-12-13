"""Publish only the current desktop packages. All links work without JavaScript."""
import hashlib
import re
import shutil
import sys
from pathlib import Path

source, site = map(Path, sys.argv[1:3])
version = sys.argv[3]
destination = site / "download"
sums = {}
for prefix in ("SHA256SUMS", "SHA256SUMS-installers"):
    for line in (source / f"{prefix}-{version}.txt").read_text().splitlines():
        checksum, filename = line.split()
        if not re.fullmatch(r"[0-9a-f]{64}", checksum) or filename in sums:
            raise ValueError(f"Invalid checksum entry for {filename}")
        sums[filename] = checksum

# First row per platform is the preferred download. Never derive a URL from browser hints.
platforms = {
    "windows": ("Windows", [
        ("-Setup.exe", "Setup.exe", "{{installer}} Windows"),
        (".zip", "ZIP", "{{portable}}"),
    ]),
    "macos": ("macOS", [
        (".dmg", "DMG", "{{installer}} · macOS 12+"),
        (".zip", "ZIP", "{{archive}} · MahiStudio.app"),
    ]),
    "linux": ("Linux", [
        (".AppImage", "AppImage", "{{run}}"),
        (".deb", "DEB", "Debian · Ubuntu"),
        (".pkg.tar.zst", "PKG.TAR.ZST", "Arch Linux · Arch Linux ARM"),
        (".tar.gz", "TAR.GZ", "{{inApp}}"),
    ]),
}
desktop = {"x86_64": "x86-64", "arm64": "ARM64"}
mac = {"arm64": "Apple Silicon", "x86_64": "Intel", "universal": "Universal"}

rows = []
checksums = []
for os_id, (system, formats) in platforms.items():
    cpus = mac if os_id == "macos" else desktop
    rows.append(f'<section id="packages-{os_id}" data-platform="{os_id}" aria-label="{system}"><h3>{system}</h3>')
    for suffix, title, description in formats:
        rows.append(f'<div class="package-row"><div><strong>{title}</strong><p>{description}</p></div><div class="files">')
        for arch, label in cpus.items():
            name = f"MahiStudio-{version}-{os_id}-{arch}{suffix}"
            if suffix == ".pkg.tar.zst":
                cpu = "aarch64" if arch == "arm64" else arch
                name = f"mahistudio-{version}-1-{cpu}{suffix}"
            target = destination / name
            shutil.copyfile(source / name, target)
            with target.open("rb") as file:
                digest = hashlib.file_digest(file, "sha256").hexdigest()
            if not target.stat().st_size or digest != sums.get(name):
                raise ValueError(f"Missing or incorrect checksum for {name}")
            line = f"{digest}  {name}\n"
            checksums.append(line)
            (destination / (name + ".sha256")).write_text(line)
            size = f"{target.stat().st_size / 1048576:.1f}".replace(".", ",") + " MiB"
            rows.append(f'<a href="download/{name}" download data-bytes="{target.stat().st_size}" data-cpu="{arch}" data-format="{title}" '
                        f'aria-label="Unduh {title} untuk {system} {label}, {size}">'
                        f'<span>{label}</span><small>{size}</small>'
                        '<img src="art/icons/studio/download.svg" alt="" width="17" height="17"></a>')
        rows.append("</div></div>")
    rows.append("</section>")

(destination / f"SHA256SUMS-{version}.txt").write_text("".join(checksums))
index = site / "index.html"
html = index.read_text()
if html.count("<!-- download-rows -->") != 1:
    raise ValueError("Missing or duplicate download list")
index.write_text(html.replace("<!-- download-rows -->", "\n".join(rows)))
