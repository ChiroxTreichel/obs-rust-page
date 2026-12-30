"""A/B driver. Use only in a disposable local scene collection, offline."""
import argparse
import json
import os
import shutil
import subprocess
import time
import uuid

import obsws_python
import psutil


def gpu():
    if shutil.which("nvidia-smi"):
        try:
            row = subprocess.check_output([
                "nvidia-smi", "-i", "0", "--query-gpu=utilization.gpu,memory.used",
                "--format=csv,noheader,nounits"], text=True, timeout=2)
            busy, mb = map(float, row.strip().split(","))
            return dict(device_gpu_percent=busy, device_vram_mib=mb)
        except (ValueError, subprocess.SubprocessError):
            pass
    return dict(device_gpu_percent=None, device_vram_mib=None)


def sample(root, seen):
    rss = threads = count = 0
    cpu = 0.0
    current = {}
    for p in [root, *root.children(recursive=True)]:
        try:
            p = seen.get(p, p)
            rss += p.memory_info().rss
            threads += p.num_threads()
            cpu += p.cpu_percent()
            count += 1
            current[p] = p
        except psutil.NoSuchProcess:
            continue
    seen.clear()
    seen.update(current)
    return dict(rss_bytes=rss, threads=threads, processes=count, cpu_percent_cores=cpu, **gpu())


def run(client, args):
    root = psutil.Process(args.pid)
    if root.name().lower() not in ("obs", "obs64.exe", "obs-studio"):
        raise ValueError("Expected OBS PID")
    if client.get_stream_status().output_active or client.get_record_status().output_active:
        raise RuntimeError("Run offline only")
    if client.get_studio_mode_enabled().studio_mode_enabled:
        raise RuntimeError("Disable Studio Mode before running this test")
    old = client.get_current_program_scene().current_program_scene_name
    scene = "rust-page-test-" + uuid.uuid4().hex
    settings = dict(width=1280, height=720, fps=30, css="body{margin:0;background:transparent;overflow:hidden}")
    if args.kind == "browser_source":
        settings.update(fps_custom=True, shutdown=False)
    else:
        settings.update(diagnostics=True, unload=False, pause=True)
    names = [f"{scene}-{i}" for i in range(args.count)]

    def create(name):
        config = dict(settings, url=f"http://127.0.0.1:8951/cases.html?case={args.case}&id={name}")
        return client.create_input(scene, name, args.kind, config, True).scene_item_id

    client.create_scene(scene)
    try:
        ids = [create(name) for name in names]
        client.set_current_program_scene(scene)
        time.sleep(10)
        if args.case == "hidden":
            for item in ids:
                client.set_scene_item_enabled(scene, item, False)
            time.sleep(2)
        seen = {}
        sample(root, seen)
        start = time.monotonic()
        for i in range(args.seconds):
            if args.case == "switch":
                client.set_current_program_scene(old if i % 2 == 0 else scene)
            if args.case == "churn":
                name = names[i % len(names)]
                client.remove_input(name)
                create(name)
            time.sleep(max(0, start+i+1-time.monotonic()))
            row = sample(root, seen)
            stats = client.send("GetStats", raw=True)
            row.update(kind=args.kind, case=args.case, count=args.count, elapsed=time.monotonic()-start,
                       obs_average_frame_ms=stats["averageFrameRenderTime"], obs_fps=stats["activeFps"],
                       obs_rendered_total=stats["renderTotalFrames"], obs_skipped_total=stats["renderSkippedFrames"])
            print(json.dumps(row), flush=True)
    finally:
        client.set_current_program_scene(old)
        client.remove_scene(scene)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pid", type=int)
    parser.add_argument("kind", choices=("browser_source","obs_rust_page"))
    parser.add_argument("case", choices="static alpha css js canvas webgl svg ws chat video images overlay hidden switch churn".split())
    parser.add_argument("count", type=int, choices=(1,5,10,20,50))
    parser.add_argument("--seconds", type=int, default=60)
    args = parser.parse_args()
    with obsws_python.ReqClient(host="127.0.0.1", port=4455, password=os.environ["OBS_WS_PASSWORD"], timeout=10) as client:
        run(client, args)
