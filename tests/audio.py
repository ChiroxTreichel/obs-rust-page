"""Check stereo from a real Servo process without opening an OS audio device."""
import contextlib
import json
import mmap
import os
from pathlib import Path
import secrets
import struct
import subprocess
import sys
import tempfile
import threading
import time

def command(value):
    data = json.dumps(value).encode()
    return struct.pack("<I", len(data)) + data

def run(renderer, address):
    size = 64 + 256 * 128 * 4
    with contextlib.ExitStack() as stack:
        root = stack.enter_context(tempfile.TemporaryDirectory())
        if os.name == 'nt':
            name = 'Local\\rust-page-' + secrets.token_hex(16)
            stack.enter_context(mmap.mmap(-1, size, tagname=name))
        else:
            f = stack.enter_context(tempfile.NamedTemporaryFile(dir='/dev/shm', prefix='rust-page-'))
            f.truncate(size)
            name = Path(f.name).name
        config = dict(software=True, isolated='test', agent='', storage='.', disk_cache=False)
        page = dict(address=address, local=not address.startswith('http'), size=[256,128],
                    zoom=100, d3d=False, css='', background=None, events=False)
        state = dict(visible=True, active=True, dirty_only=True, fps=30)
        with subprocess.Popen([renderer, '--obs-audio'], cwd=root, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE) as proc:
            frames = []
            def capture():
                while data := proc.stdout.read(3844):
                    if len(data) != 3844 or data[:4] != b'RPA1':
                        return
                    samples = struct.unpack('<960f', data[4:])
                    frames.append(tuple(max(map(abs, samples[i::2])) for i in (0,1)))
            reader = threading.Thread(target=capture)
            reader.start()
            try:
                proc.stdin.write(command({'Init':config}) + command({'Open':[1,name,page,state]}))
                proc.stdin.flush()
                started = time.monotonic()
                for _ in range(120):
                    if proc.poll() is not None or (time.monotonic() - started > 2.5 and len(frames) >= 96):
                        break
                    time.sleep(0.1)
                proc.stdin.write(command('Stop'))
                proc.stdin.flush()
                proc.wait(timeout=10)
            finally:
                if proc.poll() is None:
                    proc.kill()
                reader.join(timeout=3)
            assert proc.returncode==0, proc.returncode
            left = sum(l>0.08 and r<0.001 for l,r in frames)
            right = sum(r>0.08 and l<0.001 for l,r in frames)
            print(f'10 ms audio packets: {len(frames)}, left {left}, right {right}')
            assert 50 <= left <= 66 and 25 <= right <= 34, (left,right)

if __name__ == '__main__':
    run(str(Path(sys.argv[1]).resolve()), sys.argv[2] if len(sys.argv)>2
        else str(Path(__file__).resolve().parent/'pages'/'audio.html'))
