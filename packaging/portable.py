#!/usr/bin/env python3
"""Package prebuilt MahiStudio binaries on a POSIX host. No network or publication."""
import argparse
import hashlib
import mmap
import plistlib
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1]
DIST = PROJECT / 'dist'
VERSION = tomllib.loads((PROJECT / 'Cargo.toml').read_text())['workspace']['package']['version']
BINS = ('mahistudio', 'mstudio', 'mahistudiod')
CPU = {'arm64': 'aarch64', 'x86_64': 'x86_64'}
TRIPLES = {'macos': 'apple-darwin', 'windows': 'pc-windows-gnullvm', 'linux': 'unknown-linux-gnu'}
MAGIC = {'linux': {62: 'x86_64', 183: 'arm64'},
         'macos': {0x1000007: 'x86_64', 0x100000C: 'arm64'},
         'windows': {0x8664: 'x86_64', 0xAA64: 'arm64'}}


def check_header(f, system, arch, gui):
    header = f.read(64)
    if system == 'linux' and header.startswith(b'\x7fELF\x02\x01'):
        machine, = struct.unpack_from('<H', header, 18)
    elif system == 'windows' and header[:2] == b'MZ':
        f.seek(struct.unpack_from('<I', header, 60)[0])
        pe = f.read(96)
        if pe[:4] != b'PE\0\0' or struct.unpack_from('<H', pe, 24)[0] != 0x20b:
            raise ValueError("Expected a 64-bit PE")
        if struct.unpack_from('<H', pe, 92)[0] != (2 if gui else 3):
            raise ValueError("Wrong Windows GUI/console subsystem")
        machine, = struct.unpack_from('<H', pe, 4)
    elif system == 'macos' and header[:4] == b'\xcf\xfa\xed\xfe':
        machine, = struct.unpack_from('<I', header, 4)
    elif system == 'macos' and arch == 'universal' and header[:4] == b'\xca\xfe\xba\xbe':
        count, = struct.unpack_from('>I', header, 4)
        if count == 2 and {struct.unpack_from('>I', header, pos)[0] for pos in (8, 28)} == set(MAGIC['macos']):
            return
        raise ValueError('Invalid universal application')
    else:
        raise ValueError(f'Unexpected binary format for {system} {arch}')
    if MAGIC[system].get(machine) != arch:
        raise ValueError(f'Wrong processor for {system} {arch}')


def program(system, name):
    if system == 'windows':
        return ('MahiStudio' if name == 'mahistudio' else name) + '.exe'
    return name


def copy_tools(args, system, arch, dest):
    dest.mkdir(exist_ok=True, parents=True)
    for name in BINS:
        path = dest / program(system, name)
        if arch == 'universal':
            inputs = [str(dest.parents[2] / cpu / name) for cpu in CPU]
            subprocess.run(['llvm-lipo', '-create', *inputs, '-output', path], check=True)
        else:
            folder = args.target / f'{CPU[arch]}-{TRIPLES[system]}' / args.profile
            source = folder / (name + ('.exe' if system == 'windows' else ''))
            with source.open('rb') as f:
                check_header(f, system, arch, name == BINS[0])
            shutil.copyfile(source, path)
            subprocess.run(['llvm-strip', '-x' if system == 'macos' else '--strip-unneeded', path], check=True)
        path.chmod(0o755)
        with path.open('rb') as f:
            check_header(f, system, arch, name == BINS[0])


def check_mac_pages(path, main):
    """Check ad-hoc SHA-256 code pages on Linux. This does not assess Gatekeeper trust."""
    with path.open('rb') as source, mmap.mmap(source.fileno(), 0, access=mmap.ACCESS_READ) as data:
        bases = [0]
        if data[:4] == b'\xca\xfe\xba\xbe':
            bases = [struct.unpack_from('>I', data, pos)[0] for pos in (16, 36)]
        for base in bases:
            ncmds, = struct.unpack_from('<I', data, base + 16)
            cmd = base + 32
            for _ in range(ncmds):
                kind, size = struct.unpack_from('<II', data, cmd)
                if kind == 0x1d:  # LC_CODE_SIGNATURE
                    break
                cmd += size
            else:
                raise ValueError(f'Missing code signature in {path}')
            limit, = struct.unpack_from('<I', data, cmd + 8)
            sig = base + limit
            magic, _, count = struct.unpack_from('>III', data, sig)
            blobs = dict(struct.unpack_from('>II', data, sig + 12 + i * 8) for i in range(count))
            cd = sig + blobs[0]
            fields = struct.unpack_from('>9I4B', data, cd)
            tag, _, _, flags, hashes, _, special, pages, length, hsize, htype, _, exponent = fields
            if (magic, tag, flags & 2, length, hsize, htype) != (0xfade0cc0, 0xfade0c02, 2, limit, 32, 2):
                raise ValueError('Expected ad hoc SHA-256 signature')
            step = 1 << exponent
            if pages != (limit + step - 1) // step:
                raise ValueError('Unexpected signature page count')
            for i in range(pages):
                start = cd + hashes + i * hsize
                chunk = data[base + i * step:base + min(limit, (i + 1) * step)]
                if hashlib.sha256(chunk).digest() != data[start:start + hsize]:
                    raise ValueError(f'Invalid signed code page {i} in {path}')
            if main:
                for slot, file in [(1, 'Info.plist'), (3, '_CodeSignature/CodeResources')]:
                    digest = hashlib.sha256((path.parents[1] / file).read_bytes()).digest()
                    start = cd + hashes - slot * hsize
                    if special < slot or digest != data[start:start + hsize]:
                        raise ValueError(f'Invalid signed resource {file}')


def make_mac(args, work, arch):
    app = work / 'MahiStudio.app'
    contents = app / 'Contents'
    target = contents / 'MacOS'
    if arch == 'universal':
        for cpu in CPU:
            copy_tools(args, 'macos', cpu, work / cpu)
    copy_tools(args, 'macos', arch, target)
    (contents / 'Resources').mkdir()
    shutil.copyfile(PROJECT / 'assets/icons/mahistudio.icns', contents / 'Resources/mahistudio.icns')
    info = dict(CFBundleDisplayName='MahiStudio', CFBundleName='MahiStudio',
                CFBundleIdentifier='app.mahistudio.desktop', CFBundlePackageType='APPL',
                CFBundleVersion=VERSION, CFBundleShortVersionString=VERSION,
                CFBundleExecutable='mahistudio', CFBundleIconFile='mahistudio.icns',
                CFBundleInfoDictionaryVersion='6.0', LSMinimumSystemVersion='12.0',
                NSHighResolutionCapable=True, NSPrincipalClass='NSApplication',
                NSDocumentsFolderUsageDescription='MahiStudio membuka proyek dan catatan yang kamu pilih.',
                NSDesktopFolderUsageDescription='MahiStudio membuka proyek dan berkas yang kamu pilih.',
                NSDownloadsFolderUsageDescription='MahiStudio membuka berkas yang kamu pilih.')
    (contents / 'Info.plist').write_bytes(plistlib.dumps(info))
    # Each helper has an independent executable signature. No Developer ID is implied.
    signer = [args.rcodesign, '--config-file', '/dev/null']
    subprocess.run([*signer, 'sign', app], check=True)
    for name in BINS:
        check_mac_pages(target / name, name == BINS[0])
    return app


def documentation(folder, system, arch, profile):
    folder.mkdir(exist_ok=True)
    instructions = {
        'linux': '''Ekstrak seluruh folder ke lokasi milikmu, lalu jalankan ./MahiStudio atau ./bin/mahistudio.
CLI ada di ./bin/mstudio. Biarkan tautan bin dan folder versions tetap bersama.
Paket ini memerlukan glibc, zlib, libgcc, OpenSSL 3, D-Bus, layanan Secret Service yang aktif,
serta sesi desktop X11 atau Wayland. Untuk perintah terisolasi, pasang bubblewrap.''',
        'windows': '''Ekstrak semua berkas ZIP ke satu folder. Buka MahiStudio.exe.
Untuk mode terminal gunakan mstudio.exe. Jangan pindahkan EXE secara terpisah.
Paket pratinjau ini belum ditandatangani dengan sertifikat penerbit Windows.''',
        'macos': '''Ekstrak ZIP, pindahkan MahiStudio.app ke Applications, lalu buka aplikasi.
Target minimum macOS 12. CLI ada di MahiStudio.app/Contents/MacOS/mstudio.
Tanda tangan ad hoc untuk uji lokal. Belum menggunakan Apple Developer ID dan
belum dinotarisasi. macOS dapat menolak membuka aplikasi.''',
    }
    updates = ('Pembaruan otomatis aktif saat pertama dipasang. Ubah di Setelan → Pembaruan.\n'
               'Alamat bawaan https://studio.mahicenter.cloud/updates/\n'
               'Gunakan folder yang bisa ditulis dan pertahankan susunan paket.')
    if system != 'linux':
        updates += '\nSandbox perintah proyek hanya tersedia di Linux.'
    (folder / 'BACA-DULU.txt').write_text(
        f'MahiStudio {VERSION}  |  {system} {arch}  |  Pratinjau {profile}\n\n'
        f'{instructions[system]}\n\n{updates}\n'
        'Bahasa / Language · pilih bahasa di bilah atas chat atau Setelan → Tampilan.\n'
        'Use the language menu at the top of chat or Settings → Appearance.\n'
        'Riwayat lokal tersimpan di profil pengguna. Akses penyimpanan kunci sistem diperlukan.\n'
        'Agen opsional diunduh saat dipilih. Latar video memerlukan FFmpeg.\n', encoding='utf-8')
    for name in ['docs/providers.md', 'docs/LICENSE-models.dev', 'assets/icons/providers/LICENSE-LobeHub',
                 'examples/crew.toml', 'examples/line-edit.toml']:
        shutil.copyfile(PROJECT / name, folder / Path(name).name)
    if system == 'windows':
        shutil.copyfile(PROJECT / 'packaging/LICENSE-OpenSSL.txt', folder / 'LICENSE-OpenSSL.txt')


def verify(archive, system, arch):
    names = {program(system, tool): tool for tool in BINS}
    if system == 'linux':
        with tarfile.open(archive, 'r:gz') as tar:
            for item in tar:
                base = Path(item.name).name
                if item.isfile() and base in names:
                    if not item.mode & 0o111:
                        raise ValueError('Missing executable bit')
                    with tar.extractfile(item) as f:
                        check_header(f, system, arch, names.pop(base) == BINS[0])
    else:
        with zipfile.ZipFile(archive) as z:
            if (bad := z.testzip()) is not None:
                raise ValueError(f'Invalid CRC in {bad}')
            for item in z.infolist():
                base = Path(item.filename).name
                if base in names:
                    if system == 'macos' and not (item.external_attr >> 16) & 0o111:
                        raise ValueError('Missing executable bit')
                    with z.open(item) as f:
                        check_header(f, system, arch, names.pop(base) == BINS[0])
    if names:
        raise ValueError(f'Missing programs: {names}')


def build(args, arch):
    system = args.system
    label = f'MahiStudio-{VERSION}-{system}-{arch}'
    output = DIST / (label + ('.tar.gz' if system == 'linux' else '.zip'))
    with tempfile.TemporaryDirectory(prefix='mahistudio-') as folder:
        work = Path(folder)
        bundle = work / label
        bundle.mkdir()
        if system == 'macos':
            make_mac(args, work, arch).rename(bundle / 'MahiStudio.app')
            documentation(bundle / 'Petunjuk', system, arch, args.profile)
        elif system == 'windows':
            copy_tools(args, system, arch, bundle)
            documentation(bundle, system, arch, args.profile)
        else:
            copy_tools(args, system, arch, bundle / 'versions' / VERSION)
            (bundle / 'bin').symlink_to(f'versions/{VERSION}', target_is_directory=True)
            launch = bundle / 'MahiStudio'
            launch.write_text('#!/bin/sh\nexec "$(dirname -- "$0")/bin/mahistudio" "$@"\n')
            launch.chmod(0o755)
            documentation(bundle, system, arch, args.profile)
            apps = bundle / 'share/applications'
            apps.mkdir(parents=True)
            shutil.copyfile(PROJECT / 'packaging/linux/mahistudio.desktop', apps / 'mahistudio.desktop')
            for icon in (PROJECT / 'assets/icons/png').glob('*.png'):
                icons = bundle / f'share/icons/hicolor/{icon.stem}x{icon.stem}/apps'
                icons.mkdir(parents=True)
                shutil.copyfile(icon, icons / 'mahistudio.png')
        with tempfile.NamedTemporaryFile(dir=DIST, delete=False) as temp:
            draft = Path(temp.name)
        try:
            if system == 'linux':
                with tarfile.open(draft, 'w:gz', compresslevel=5) as tar:
                    tar.add(bundle, arcname=label)
            else:
                with zipfile.ZipFile(draft, 'w', zipfile.ZIP_DEFLATED, compresslevel=5) as z:
                    for path in sorted(bundle.rglob('*')):
                        if path.is_file():
                            z.write(path, path.relative_to(bundle if system == 'macos' else work))
            verify(draft, system, arch)
            with draft.open('rb') as f:
                digest = hashlib.file_digest(f, 'sha256').hexdigest()
            draft.chmod(0o644)
            draft.replace(output)
            Path(str(output) + '.sha256').write_text(f'{digest}  {output.name}\n')
            print(f'OK {output.name}  {output.stat().st_size:,} bytes', flush=True)
        finally:
            draft.unlink(missing_ok=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('system', choices=TRIPLES)
    parser.add_argument('--target', type=Path, default=PROJECT / 'target')
    parser.add_argument('--profile', choices=['debug', 'release'], default='debug')
    parser.add_argument('--arch', choices=[*CPU, 'universal'])
    parser.add_argument('--rcodesign', default='rcodesign')
    options = parser.parse_args()
    if options.arch == 'universal' and options.system != 'macos':
        parser.error('Universal binaries are for macOS only')
    DIST.mkdir(exist_ok=True)
    for cpu in ([options.arch] if options.arch else [*CPU, *(['universal'] if options.system == 'macos' else [])]):
        build(options, cpu)
