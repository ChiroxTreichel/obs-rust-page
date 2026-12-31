"""Test the shipped adapter with native OBS FFmpeg libraries, even without GL."""
import ctypes as c
from pathlib import Path
import sys


class Info(c.Structure):
    _fields_ = [(name, c.c_int) for name in ("width", "height", "duration", "audio")]


Callback = c.CFUNCTYPE(c.c_int, c.c_void_p, c.c_int, c.POINTER(c.c_float), c.c_int)


def verify(lib, filename):
    samples = (c.c_float * (2 * 48000 * 2))()

    @Callback
    def save(_, pos, data, n):
        if pos < 0 or n <= 0 or 2 * (pos + n) > len(samples):
            return 0
        samples[2 * pos:2 * (pos + n)] = data[:2 * n]
        return 1

    buf = filename.read_bytes()
    info = Info()
    handle = lib.rp_media_open(buf, len(buf), 1, c.byref(info), save, None)
    assert handle, f"Could not open {filename}"
    try:
        assert (info.width, info.height, info.audio) == (96, 64, 1)
        assert 57000 <= info.duration <= 59000, info.duration
        image = c.create_string_buffer(4 * info.width * info.height)
        # Rewind the same decoder after the last frame.
        for time, left in [(12000, True), (40800, False), (12000, True)]:
            assert lib.rp_media_frame(handle, time, image, len(image)) == 1
            b, g, r, a = image[:4]
            assert a == 255 and g < 20
            assert (r > 235 and b < 20) if left else (b > 235 and r < 20)
            assert image.raw[4 * 72 + 3] == (0 if filename.suffix == ".webm" else 255)
            peaks = [max(map(abs, samples[time*2+k:time*2+960:2])) for k in (0, 1)]
            assert peaks[0 if left else 1] > .10 and peaks[1 if left else 0] < .01, peaks
        print("PASS", filename.name, "video, alpha, embedded stereo, rewind")
    finally:
        lib.rp_media_close(handle)


def main():
    lib = c.CDLL(str(Path(sys.argv[1]).resolve()), winmode=0x900)
    lib.rp_media_open.argtypes = [c.c_char_p, c.c_int, c.c_int, c.POINTER(Info), Callback, c.c_void_p]
    lib.rp_media_open.restype = c.c_void_p
    lib.rp_media_frame.argtypes = [c.c_void_p, c.c_int, c.c_char_p, c.c_int]
    lib.rp_media_close.argtypes = [c.c_void_p]
    lib.rp_media_close.restype = None
    for name in ("pulse.webm", "pulse.mp4"):
        verify(lib, Path(__file__).parent / "media" / name)


if __name__ == "__main__":
    main()
