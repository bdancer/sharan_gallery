# /// script
# dependencies = ["pillow"]
# ///
"""Recently Deleted on a real phone (`ssh jolla`), nothing installed:  uv run tools/phone.py

Only made-up pictures in a new folder under ~/gallery-test are touched, never the photos of the phone. The program
runs there with fingers from a script: a photo is deleted in the viewer, taken back with Undo and deleted again; all
others are deleted at once, after the question; two are recovered and one is deleted for good. Then the files are
counted, and the pictures of each step come to shots/deleted/. The second photo is tall and nearly white: what is
written over it in the viewer must still be readable.

It stops if the phone is locked, and never unlocks it. Folders of earlier runs stay on the phone.
"""

import io
import subprocess
import sys
import tarfile
import time
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "shots/deleted"
DIR = f"gallery-test/deleted-{time.strftime('%m%d-%H%M%S')}"
MCE = "dbus-send --system --print-reply --dest=com.nokia.mce /com/nokia/mce/request com.nokia.mce.request"
# the display stays on while the window is tested: each request holds for a minute
AWAKE = f"(while sleep 20; do {MCE}.req_display_blanking_pause; done) >/dev/null 2>&1 & A=$!; trap 'kill $A' EXIT; {MCE}.req_display_blanking_pause >/dev/null;"
COUNT = 30
# places in units, 387 across the screen: see src/script.rs
STEPS = """
wait 2500; shot 01-photos.ppm
tap 60 220; wait 900; tap 336 793; wait 700; shot 02-deleted-in-viewer.ppm
tap 340 720; wait 1200; shot 03-undone.ppm
turn 1; wait 1000; tap 700 61; wait 800; shot 04-details-on-its-side.ppm; tap 40 200; wait 500; turn 0; wait 1000
tap 336 793; wait 5400; shot 05-deleted-again.ppm
tap 38 66; wait 700
hold 60 220; wait 300; tap 330 66; wait 400; shot 06-all-chosen.ppm; tap 327 793; wait 700; shot 07-question.ppm
tap 245 802; wait 500
hold 60 220; wait 300; tap 330 66; wait 300; tap 327 793; wait 700; tap 330 802; wait 900; shot 08-all-deleted.ppm
tap 245 796; wait 900; shot 09-albums.ppm
tap 190 211; wait 1200; shot 10-recently-deleted.ppm
tap 60 170; wait 200; tap 190 170; wait 400; shot 11-chosen.ppm
tap 104 793; wait 1000; shot 12-recovered.ppm
tap 60 170; wait 300; tap 282 793; wait 700; shot 13-for-good.ppm
tap 330 802; wait 1000; shot 14-deleted-for-good.ppm
close
"""


def phone(script, data=None):
    p = subprocess.run(
        ["ssh", "jolla", script],
        check=False,
        input=data,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    if p.returncode:
        sys.exit(f"FAILED on the phone:\n{p.stdout[-3000:].decode(errors='replace')}")
    return p.stdout


def pictures():
    """A tar file of made-up photos: a color and a number each."""
    b = io.BytesIO()
    with tarfile.open(fileobj=b, mode="w") as tar:
        for n in range(1, COUNT + 1):
            tall = n == 2
            size, color = (
                ((1032, 2272), (246, 246, 240))
                if tall
                else ((1200, 1600), (8 * n, 255 - 8 * n, 120))
            )
            image = Image.new("RGB", size, color)
            draw = ImageDraw.Draw(image)
            x, y = size[0] // 2, size[1] // 2
            draw.ellipse(
                (x - 300, y - 300, x + 300, y + 300),
                fill=(255, 255, 255),
                outline=(0, 0, 0),
                width=6,
            )
            draw.text((x, y), str(n), fill=(0, 0, 0), anchor="mm", font_size=320)
            jpeg = io.BytesIO()
            image.save(jpeg, "JPEG", quality=85)
            info = tarfile.TarInfo(f"made-up-{n:02}.jpg")
            info.size, info.mtime = jpeg.tell(), time.time() - 60 * n
            tar.addfile(info, io.BytesIO(jpeg.getvalue()))
    return b.getvalue()


subprocess.run(
    ["uv", "run", "../sharan/shared/check.py", "build", "--release"],
    cwd=ROOT,
    check=True,
)
if b'"unlocked"' not in phone(f"{MCE}.get_tklock_mode"):
    sys.exit("The phone is locked: nothing was tested.")
phone(f"mkdir -p {DIR}/pictures && cd {DIR}/pictures && tar xo", pictures())
program = (ROOT / "target/aarch64-unknown-linux-gnu/release/gallery").read_bytes()
phone(f"cat > {DIR}/gallery && chmod 755 {DIR}/gallery", program)
steps = "; ".join(STEPS.split("\n")).strip("; ")
print(
    phone(
        f'cd {DIR}; {AWAKE} ./gallery --folder pictures --for 90 --log --do "{steps}" 2>&1'
    ).decode(errors="replace")
)

files = phone(f"cd {DIR}/pictures && find . -type f").decode().split()
kept = [f for f in files if f.count("/") == 1]
deleted = [f for f in files if f.startswith("./.recently-deleted/")]
thumbnails = [f for f in files if f.startswith("./.gallery/thumbs/")]
print(
    f"{len(kept)} photos, {len(deleted)} in Recently Deleted, {len(thumbnails)} thumbnails"
)

OUT.mkdir(parents=True, exist_ok=True)
with tarfile.open(
    fileobj=io.BytesIO(phone(f"cd {DIR} && tar c *.ppm | gzip -1")), mode="r:gz"
) as tar:
    for member in tar.getmembers():
        Image.open(tar.extractfile(member)).save(
            OUT / Path(member.name).with_suffix(".png").name
        )
print(f"pictures in {OUT}")

# one came back with Undo and was deleted again; two were recovered, one was deleted for good
if (len(kept), len(deleted)) != (2, COUNT - 3):
    sys.exit(
        f"FAILED: expected 2 photos and {COUNT - 3} in Recently Deleted: {sorted(files)}"
    )
# only what is shown has a thumbnail: nothing is left of the photo that is gone for good
if len(thumbnails) > COUNT - 3:
    sys.exit(f"FAILED: thumbnails of deleted photos are left: {len(thumbnails)}")
print("Recently Deleted works")
