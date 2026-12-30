"""Measure the standalone renderer in the live test. Start serve.py first."""
import subprocess
import sys
import time
from pathlib import Path

import psutil

root = Path(__file__).resolve().parents[1]
suffix = ".exe" if sys.platform == "win32" else ""
program = root / "target" / "debug" / "examples" / ("live" + suffix)
for count in (1, 5, 10, 20, 50):
    test = subprocess.Popen([program, str(count)])
    parent = psutil.Process(test.pid)
    rss = threads = 0
    while test.poll() is None:
        for renderer in parent.children():
            try:
                rss = max(rss, renderer.memory_info().rss)
                threads = max(threads, renderer.num_threads())
            except psutil.NoSuchProcess:
                pass
        time.sleep(0.1)
    print(f"views={count} rss_mib={rss // 1048576} threads={threads} exit={test.returncode}", flush=True)
    if test.returncode:
        raise SystemExit(test.returncode)
