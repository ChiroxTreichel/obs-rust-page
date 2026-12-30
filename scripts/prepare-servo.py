"""Apply the finite-clip replay fix to a build-local copy of servo-script 0.9.0.

The upstream file and the change to it are subject to MPL-2.0.
https://mozilla.org/MPL/2.0/
"""
import json
from pathlib import Path
import shutil
import subprocess
import sys

# At EndOfStream Servo demotes readyState to HAVE_CURRENT_DATA. A seek on
# an already decoded clip completes without another download or metadata
# event. Restore readiness so play() on the same element can resume.
ANCHOR = """        self.seeking.set(false);

        self.current_seek_position.set(f64::NAN);"""
FIX = """
        if self.ready_state.get() == ReadyState::HaveCurrentData &&
            self.current_playback_position.get() < self.Duration() {
            self.change_ready_state(cx, ReadyState::HaveEnoughData);
        }"""


def prepare():
    root = Path(__file__).resolve().parents[1]
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1",
        "--filter-platform", sys.argv[1],
    ], cwd=root))
    package, = (p for p in metadata["packages"] if p["name"] == "servo-script")
    if package["version"] != "0.9.0":
        raise RuntimeError("Recheck HTML media replay after upgrading Servo")
    source = Path(package["manifest_path"]).parent
    destination = root / "target" / "servo-script-replay"
    media = Path("dom/html/embedded_content/htmlmediaelement.rs")
    original = (source / media).read_text(encoding="utf-8")
    if original.count(ANCHOR) != 1:
        raise RuntimeError("Unexpected Servo seek implementation")
    patched = original.replace(ANCHOR, ANCHOR + FIX)
    output = destination / media
    if output.is_file() and output.read_text(encoding="utf-8") == patched:
        return
    shutil.copytree(source, destination, dirs_exist_ok=True)
    output.write_text(patched, encoding="utf-8")


if __name__ == "__main__":
    prepare()
