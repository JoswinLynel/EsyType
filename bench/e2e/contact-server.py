"""Stand-in for the EsyAI website's /api/contact in contact-e2e.ps1: records each POST body (one JSON per line in
sent.jsonl) and answers as mode.txt says: "ok" (200) or "fail" (500 with a message, as the website does)."""
import json
import os
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer

port, folder = int(sys.argv[1]), sys.argv[2]


class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        with open(os.path.join(folder, "sent.jsonl"), "ab") as f:
            f.write(body.replace(b"\n", b" ") + b"\n")
        mode = open(os.path.join(folder, "mode.txt")).read().strip()
        ok = mode == "ok" and self.path == "/api/contact" and self.headers.get("Content-Type") == "application/json"
        reply = json.dumps({"success": True} if ok else {"message": "Mail server down"}).encode()
        self.send_response(200 if ok else 500)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(reply)

    def log_message(self, *args):
        pass


HTTPServer(("127.0.0.1", port), Handler).serve_forever()
