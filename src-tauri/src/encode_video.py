"""Saves an ATLAS animation as a video (Owner, 9 Dec). Runs on ComfyUI's Python, which already has PyAV
with H.264, so nothing extra is installed.

    python encode_video.py OUT FPS WIDTH HEIGHT [AUDIO]

Frames arrive on stdin as (4-byte little-endian length, JPEG bytes); a length of 0 ends the video.
With AUDIO the file is a .mov with 48 kHz / 24-bit PCM sound (never compressed: Owner's rule), cut to the
video's length. Prints "done SECONDS" at the end, or "error ..." on failure.
"""
import io
import struct
import sys

import av
from PIL import Image


def main() -> None:
    out, fps, w, h = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
    audio_path = sys.argv[5] if len(sys.argv) > 5 else None
    box = av.open(out, mode="w")
    v = box.add_stream("libx264", rate=fps)
    v.width, v.height, v.pix_fmt = w, h, "yuv420p"
    v.options = {"crf": "17", "preset": "veryfast"}
    a = None
    if audio_path:
        a = box.add_stream("pcm_s24le", rate=48000)
        a.layout = "stereo"
    stdin = sys.stdin.buffer
    n = 0
    while True:
        head = stdin.read(4)
        if len(head) < 4:
            break
        size = struct.unpack("<I", head)[0]
        if size == 0:
            break
        img = Image.open(io.BytesIO(stdin.read(size))).convert("RGB")
        if img.size != (w, h):
            img = img.resize((w, h))
        for packet in v.encode(av.VideoFrame.from_image(img)):
            box.mux(packet)
        n += 1
    for packet in v.encode():
        box.mux(packet)
    secs = n / fps
    if a is not None:
        src = av.open(audio_path)
        resample = av.AudioResampler(format="s32", layout="stereo", rate=48000)
        done = 0
        for frame in src.decode(audio=0):
            for f in resample.resample(frame):
                if done >= secs * 48000:
                    break
                f.pts = None
                done += f.samples
                for packet in a.encode(f):
                    box.mux(packet)
        for packet in a.encode():
            box.mux(packet)
        src.close()
    box.close()
    print(f"done {secs:.2f}", flush=True)


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # noqa: BLE001 - the app shows the reason
        print(f"error {e}", flush=True)
        sys.exit(1)
