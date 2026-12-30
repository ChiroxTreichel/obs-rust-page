"""Serve deterministic local overlays and a WebSocket alert feed."""
import asyncio
import http.server
import json
import threading
from functools import partial
from pathlib import Path
from websockets.asyncio.server import serve

async def alerts(ws):
    i = 0
    while True:
        i += 1
        await ws.send(json.dumps({"alert": f"Follower {i}"}))
        try:
            await asyncio.wait_for(ws.wait_closed(), timeout=3)
            return
        except asyncio.TimeoutError:
            pass

async def main():
    directory = Path(__file__).parent / "pages"
    handler = partial(http.server.SimpleHTTPRequestHandler, directory=directory)
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 8951), handler)
    async with serve(alerts, "127.0.0.1", 8952):
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        await asyncio.Future()

if __name__ == "__main__":
    asyncio.run(main())
