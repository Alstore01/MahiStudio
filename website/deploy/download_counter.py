"""Aggregate complete MahiStudio package transfers. No public write endpoint."""
import argparse
from datetime import datetime
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import tempfile
import time

# Standard combined lines, plus the two optional fields in mahi_download.
LINE = re.compile(
    rb'(\S+) \S+ \S+ \[([^\]]+)\] "GET /download/([a-zA-Z0-9._-]+)(?:\?[^ ]*)? HTTP/[0-9.]+" '
    rb'(200|206) (\d+) "[^"]*" "([^"]*)"(?: "([^"]*)" "([^"]*)")?\n'
)
ROBOT = re.compile(rb'bot|spider|crawler|scrapy|headless|preview|monitor|lighthouse|'
                   rb'python-requests|python-urllib|playwright|mahistudio-updater',re.I)
WINDOW = 6 * 3600

def platform(name):
    if re.fullmatch(r'mahistudio-\d+\.\d+\.\d+-\d+-(?:aarch64|x86_64)\.pkg\.tar\.zst',name):
        return 'linux'
    match = re.fullmatch(r'MahiStudio-\d+\.\d+\.\d+-(windows|macos|linux)-(?:arm64|x86_64|universal)'
                         r'(?:-Setup\.exe|\.zip|\.dmg|\.AppImage|\.tar\.gz|\.deb)',name)
    return match[1] if match else None

def packages(directory):
    sizes = {}
    for manifest in directory.glob('SHA256SUMS-*.txt'):
        for line in manifest.read_text().splitlines():
            parts = line.split()
            if len(parts) != 2 or not re.fullmatch('[0-9a-f]{64}',parts[0]):
                continue
            name = parts[1]
            path = directory / name
            if platform(name) and path.is_file() and not path.is_symlink():
                sizes[name] = path.stat().st_size
    if not sizes:
        raise ValueError('No release manifest found')
    return sizes

def add_range(intervals,start,end):
    result = []
    for a,b in sorted([*intervals,[start,end]]):
        if result and a <= result[-1][1]:
            result[-1][1] = max(b,result[-1][1])
        else:
            result.append([a,b])
    return result

def record(state,sizes,line):
    match = LINE.fullmatch(line)
    if not match:
        return
    addr,stamp,filename,status,amount,agent,interval,completed = match.groups()
    name = filename.decode('ascii')
    size = sizes.get(name)
    if not size or agent in (b'',b'-') or ROBOT.search(agent):
        return
    sent = int(amount)
    if not 0 < sent <= size:
        return
    if status == b'206':
        r = re.fullmatch(rb'bytes (\d+)-(\d+)/(\d+)',interval or b'')
        if not r:
            return
        start,end,total = map(int,r.groups())
        if total != size or end >= size or sent > end-start+1:
            return
    else:
        start = 0
    if sent == size and completed not in (None,b'OK'):
        return
    # Old logs do not contain ranges. Never add up arbitrary partial requests.
    if sent < size and completed is None:
        return
    key = hashlib.blake2b(b'\0'.join([addr,agent,filename]),digest_size=16,
                          key=bytes.fromhex(state['salt'])).hexdigest()
    pending = state['pending']
    if sent < size:
        when = int(datetime.strptime(stamp.decode('ascii'),'%d/%b/%Y:%H:%M:%S %z').timestamp())
        last,ranges = pending.get(key,(when,[]))
        merged = add_range(ranges if abs(when-last) <= WINDOW else [],start,start+sent)
        if merged != [[0,size]]:
            if len(merged) <= 128 and (key in pending or len(pending) < 4096):
                pending[key] = [when,merged]
            return
    pending.pop(key,None)
    counts = state['files']
    counts[name] = counts.get(name,0)+1

def write_json(path,value,public=False):
    content=(json.dumps(value,sort_keys=True,separators=(',',':'))+'\n').encode()
    if path.is_file() and path.read_bytes()==content:
        return
    with tempfile.NamedTemporaryFile(dir=path.parent,delete=False) as tmp:
        tmp.write(content)
        if public:
            os.fchmod(tmp.fileno(),0o644)
        tmp.flush()
        os.fsync(tmp.fileno())
    os.replace(tmp.name,path)
    fd = os.open(path.parent,os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)

def summarize(state):
    totals = dict(windows=0,macos=0,linux=0)
    for name,n in state['files'].items():
        totals[platform(name)] += n
    return dict(total=sum(totals.values()),platforms=totals,files=state['files'])

def fingerprint(log,offset):
    # Detect truncate-and-replace even if the same inode is reused.
    return hashlib.sha256(os.pread(log.fileno(),min(512,offset),max(0,offset-512))).hexdigest()

def update(logfile,directory,private,output):
    with (private/'counter.lock').open('a') as lock:
        fcntl.flock(lock,fcntl.LOCK_EX)
        path=private/'state.json'
        state=json.loads(path.read_bytes()) if path.exists() else dict(
            salt=os.urandom(32).hex(),pending={},files={},offsets={})
        sizes=packages(directory)
        offsets={}
        # Ubuntu logrotate moves yesterday's log to .1 before compressing it the next day.
        for source in (logfile.with_name(logfile.name+'.1'),logfile):
            try:
                log=source.open('rb')
            except FileNotFoundError:
                continue
            with log:
                stat=os.fstat(log.fileno())
                file_id=f'{stat.st_dev}-{stat.st_ino}'
                if file_id in offsets:
                    continue
                offset,tail=state['offsets'].get(file_id,(0,None))
                if offset>stat.st_size or fingerprint(log,offset)!=tail:
                    offset=0
                log.seek(offset)
                for line in log:
                    if not line.endswith(b'\n'):
                        break
                    record(state,sizes,line)
                    offset += len(line)
                offsets[file_id]=[offset,fingerprint(log,offset)]
        if not offsets:
            raise FileNotFoundError(logfile)
        state['offsets']=offsets
        cutoff=time.time()-WINDOW
        state['pending']={k:v for k,v in state['pending'].items() if v[0]>=cutoff}
        # Replace the totals + cursors together. A restart republishes the same result.
        write_json(path,state)
        write_json(output,summarize(state),public=True)

if __name__=='__main__':
    p=argparse.ArgumentParser()
    for name in ['log','packages','state','output']:
        p.add_argument(name,type=Path)
    args=p.parse_args()
    update(args.log,args.packages,args.state,args.output)
