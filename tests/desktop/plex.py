"""Exercise the Plex artist and AVPlayer check with generated silence on loopback."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from io import BytesIO
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
from urllib.parse import urlsplit
import wave


audio = BytesIO()
with wave.open(audio, "wb") as writer:
    writer.setparams((1, 2, 8000, 0, "NONE", "not compressed"))
    writer.writeframes(bytes(16000))

track = {"type": "track", "ratingKey": "7", "title": "Silence", "grandparentTitle": "Aurora",
         "Media": [{"Part": [{"key": "/library/parts/7/silence.wav"}]}]}
routes = {
    "/library/sections": {"Directory": [{"type": "artist"}]},
    "/hubs/search": {"Hub": [{"Metadata": [{"type": "artist", "ratingKey": "5", "title": "Aurora"}]}]},
    "/library/metadata/5/allLeaves": {"Metadata": [track]},
    "/library/metadata/7": {"Metadata": [track]},
}
served = threading.Event()


class Plex(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        url = urlsplit(self.path)
        if url.path in routes and self.headers.get("X-Plex-Token") == "fixture":
            data = json.dumps({"MediaContainer": routes[url.path]}).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
        elif url.path == "/library/parts/7/silence.wav" and url.query == "X-Plex-Token=fixture":
            data = audio.getvalue()
            match = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
            if match:
                start = int(match[1])
                end = min(int(match[2] or len(data)), len(data) - 1)
                self.send_response(206)
                self.send_header("Content-Range", f"bytes {start}-{end}/{len(data)}")
                data = data[start:end + 1]
            else:
                self.send_response(200)
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Type", "audio/wav")
            served.set()
        else:
            self.send_error(404)
            return
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


with tempfile.TemporaryDirectory() as home, ThreadingHTTPServer(("127.0.0.1", 0), Plex) as server:
    threading.Thread(target=server.serve_forever, daemon=True).start()
    env = dict(os.environ, HOME=home, PLEX_BASE_URL=f"http://127.0.0.1:{server.server_port}",
               PLEX_TOKEN="fixture", PLEX_TEST_ARTIST="Aurora", MEDIA_FINDER_KEYWORDS_ONLY="1")
    env.pop("MUSIC_ASSISTANT_BASE_URL", None)
    env.pop("MUSIC_ASSISTANT_TOKEN", None)
    subprocess.run([sys.argv[1], "--ignored", "--exact", "providers::tests::live_plex_artist"],
                   env=env, check=True, timeout=90)
    assert served.is_set(), "AVPlayer did not request the generated track"
