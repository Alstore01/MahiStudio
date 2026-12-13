"""Sign verified Windows and macOS release archives at their existing /download/ URLs."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import zipfile

site = Path(sys.argv[1])
version = sys.argv[2]
packaging = Path(__file__).resolve().parent.parent / 'packaging'
sys.path.insert(0, str(packaging))
from portable import verify

notes = os.environ.get('MAHISTUDIO_RELEASE_NOTES') or f'MahiStudio {version} · Windows, macOS & Linux'
if len(notes.encode()) > 2048:
    raise ValueError('Release notes too long')
for system, arches in [('windows', ('x86_64', 'arm64')), ('macos', ('x86_64', 'arm64', 'universal'))]:
    for arch in arches:
        target = f'{system}-{arch}'
        path = site / 'download' / f'MahiStudio-{version}-{target}.zip'
        verify(path, system, arch)
        with zipfile.ZipFile(path) as archive:
            files = archive.namelist()
            if system == 'macos':
                mandatory = ['MahiStudio.app/Contents/'+name for name in
                             ['Info.plist', 'MacOS/mahistudio','MacOS/mstudio','MacOS/mahistudiod',
                              'Resources/mahistudio.icns','_CodeSignature/CodeResources']]
            else:
                mandatory = [path.stem+'/'+name for name in ['MahiStudio.exe','mstudio.exe','mahistudiod.exe']]
            if any(files.count(name) != 1 for name in mandatory):
                raise ValueError(f'Invalid update layout in {path.name}')
        with path.open('rb') as stream:
            meta = dict(bytes=path.stat().st_size, sha256=hashlib.file_digest(stream, 'sha256').hexdigest())
        manifest = dict(channel='mahistudio-stable-v1',version=version,target=target,
                        notes=notes,files={path.name:meta})
        base = site / 'updates' / f'stable-{target}'
        base.with_suffix('.json').write_bytes(json.dumps(manifest,ensure_ascii=False).encode())
        subprocess.run([packaging / 'sign-manifest.sh', base],check=True)
