"""Loopback-only HTTP fixture for manual WebView2 download tests."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import html
import time


class TestPages(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path not in ("/small", "/slow", "/broken"):
            title = html.escape(self.path)
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            ticker = (
                "<script>let n=0;setInterval(()=>document.title='Live '+(++n),500)</script>"
                if self.path == "/live" else ""
            )
            self.wfile.write((
                f"<title>QA {title}</title><h1>Page {title}</h1>{ticker}"
                '<p><a href="/small">Small</a><p><a href="/slow">Slow</a>'
                '<p><a href="/broken">Broken</a>'
            ).encode())
            return

        blocks = 1 if self.path == "/small" else 300
        self.send_response(200)
        self.send_header("Content-Disposition", 'attachment; filename="rux-test.txt"')
        self.send_header("Content-Type", "application/octet-stream")
        self.send_header("Content-Length", str(blocks * 4096))
        self.end_headers()
        for _ in range(blocks):
            try:
                self.wfile.write(b"Rux!" * 1024)
            except OSError:
                break
            if self.path == "/broken":
                break
            if self.path == "/slow":
                time.sleep(0.15)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 18756), TestPages).serve_forever()
