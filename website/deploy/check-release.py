"""Verify public release files against a built site without downloading all packages."""
import hashlib
import json
from pathlib import Path
import sys
from urllib.request import Request, urlopen

SITE = Path(sys.argv[1])
BASE = 'https://studio.mahicenter.cloud/'
checks = list((SITE / 'download').glob('SHA256SUMS-*.txt'))
if len(checks) != 1:
    raise ValueError('Expected a single combined checksum manifest')

def verify(path, full=True):
    file = SITE / path
    href = BASE + path
    headers = {'Accept-Encoding': 'identity'}
    if not full:
        headers['Range'] = 'bytes=0-1023'
    with urlopen(Request(href,headers=headers),timeout=25) as response:
        if response.url != href:
            raise ValueError('Unexpected redirect for '+path)
        if full:
            expected = file.read_bytes()
            if response.status != 200 or response.read(len(expected)+1) != expected:
                raise ValueError('Content mismatch for '+path)
        else:
            with file.open('rb') as stream:
                expected = stream.read(1024)
            if (response.status != 206 or response.headers.get('Content-Range') != f'bytes 0-1023/{file.stat().st_size}'
                    or response.read(1025) != expected or response.headers.get_content_type() != 'application/octet-stream'):
                raise ValueError('Range, content type or size mismatch for '+path)
    print('OK',path,flush=True)

for filename in ['index.html','studio.css','studio.js','locale.js','language.css','art/mascot.png',
                 'art/icons/index.html','art/icons/locale.js','art/icons/gallery.js','art/icons/gallery.css']:
    verify(filename)
verify('download/'+checks[0].name)
for line in checks[0].read_text().splitlines():
    digest,name=line.split()
    if Path(name).name != name:
        raise ValueError('Package filename expected')
    with (SITE/'download'/name).open('rb') as file:
        if hashlib.file_digest(file,'sha256').hexdigest() != digest:
            raise ValueError('Local file mismatch '+name)
    verify('download/'+name,False)
for channel in ['stable','stable-arm64','stable-windows-x86_64','stable-windows-arm64',
                'stable-macos-x86_64','stable-macos-arm64','stable-macos-universal']:
    manifest = 'updates/'+channel+'.json'
    verify(manifest)
    verify('updates/'+channel+'.sig')
    feed=json.loads((SITE/manifest).read_text())
    for name,meta in feed['files'].items():
        if feed['target'].startswith('linux-'):
            path='updates/'+feed['version']+'/'+feed['target']+'/'+name
            verify(path,False)
        else:
            expected=f"MahiStudio-{feed['version']}-{feed['target']}.zip"
            if name!=expected or len(feed['files'])!=1:
                raise ValueError('Unexpected update archive '+name)
            path='download/'+name
        local=SITE/path
        with local.open('rb') as stream:
            if local.stat().st_size!=meta['bytes'] or hashlib.file_digest(stream,'sha256').hexdigest()!=meta['sha256']:
                raise ValueError('Feed payload mismatch '+name)
