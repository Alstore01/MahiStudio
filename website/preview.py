"""Loopback-only static preview of a built MahiStudio release."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys

site = Path(sys.argv[1]).resolve(strict=True)
port = int(sys.argv[2]) if len(sys.argv) > 2 else 8080
headers = [line.strip().split(': ',1) for line in (site/'_headers').read_text().splitlines() if line.startswith('  ')]

class Preview(SimpleHTTPRequestHandler):
    def end_headers(self):
        for name, value in headers:
            self.send_header(name, value)
        self.send_header('Cache-Control', 'no-cache')
        super().end_headers()

    def list_directory(self, path):
        self.send_error(404)

    def guess_type(self, path):
        if Path(path).parent.name == 'download' and not path.endswith(('.txt','.sha256')):
            return 'application/octet-stream'
        return super().guess_type(path)

with ThreadingHTTPServer(('127.0.0.1', port), partial(Preview, directory=str(site))) as server:
    server.serve_forever()
