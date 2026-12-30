"""Generate disposable test pulses with FFmpeg and serve them on loopback."""
import functools
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import sys
import tempfile
import threading
from pathlib import Path
import subprocess
from audio import run

def check(renderer):
    html = (Path(__file__).parent / "pages" / "audio.html").read_text()
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        server = ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(
            SimpleHTTPRequestHandler, directory=directory))
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            for ext in ["wav", "mp3", "ogg", "flac", "m4a"]:
                for chan, expr in [("left", "c0=c0|c1=0*c0"), ("right", "c0=0*c0|c1=c0")]:
                    subprocess.run(["ffmpeg","-v","error","-f","lavfi","-i",
                                    "sine=frequency=997:sample_rate=44100:duration=0.3",
                                    "-af",f"pan=stereo|{expr}",str(root/f"{chan}.{ext}")],check=True)
                fixture = html.replace('"data:audio/wav;base64," + btoa(String.fromCharCode(...wav(0)))',
                                       f'"left.{ext}"').replace("wav(1).buffer",
                                       f'await (await fetch("right.{ext}")).arrayBuffer()')
                (root/"audio.html").write_text(fixture)
                print(ext,flush=True)
                run(renderer,f"http://127.0.0.1:{server.server_port}/audio.html")
        finally:
            server.shutdown()
            server.server_close()
            thread.join()

if __name__ == "__main__":
    check(str(Path(sys.argv[1]).resolve()))
