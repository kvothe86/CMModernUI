r"""The staff portraits for the monthly staff reports (staff.rs), from one Gemini sheet (user
2026-12-16: "generated artwork van gemini, als 1 sheet van 40 gezichten"): staff_faces\sheet40.png,
8 x 5 painted portraits on grey, white gutters, everyone in a chroma green polo with a magenta
collar, so the clothing mask is just those two colours (the prompt: `PROMPT`). The 9 photos
staff_faces\1..9.webp of 2026-11-24 are no longer used.

Writes src\staff_faces.bin: for each face N x N pixels of 6 bytes:
  R, G, B   the picture
  main      0..255 how much of the pixel is shirt (the club's first colour)
  trim      0..255 how much is collar (the second colour)
  shade     the pixel's light against its clothing part's average, x 128 (folds and shadows)

python staff_faces.py [preview.png]   (the preview: each face as cut and in two kits)
"""
import sys
from pathlib import Path

import cv2
import numpy as np

N = 80
HERE = Path(__file__).parent
OUT = HERE / "src" / "staff_faces.bin"
SHEET = HERE / "staff_faces" / "sheet40.png"
PROMPT = """40 head-and-shoulders staff portraits, 8 columns x 5 rows, hand-painted game artwork,
varied ages / origins / hair / beards / glasses, a few women; all in a plain chroma green
(#00C040) polo with a magenta (#E000E0) collar and placket; flat light grey background."""


def runs(mask):
    """[start, end) of each run of True."""
    d = np.diff(np.r_[0, mask.astype(np.int8), 0])
    return list(zip(np.flatnonzero(d == 1), np.flatnonzero(d == -1)))


def cells(img):
    """The 40 cells (x0, y0, x1, y1), row by row: what lies between the white gutters."""
    white = img.min(axis=2) > 242
    cols = [r for r in runs(white.mean(axis=0) < 0.9) if r[1] - r[0] > 50]
    rows = [r for r in runs(white.mean(axis=1) < 0.9) if r[1] - r[0] > 50]
    assert (len(cols), len(rows)) == (8, 5), (len(cols), len(rows))
    return [(c[0], r[0], c[1], r[1]) for r in rows for c in cols]


def build(img, cell):
    x0, y0, x1, y1 = cell
    h = y1 - y0
    # the square: the head and the collar, a little in from the cell's top and bottom
    side = int(h * 0.88)
    cx = (x0 + x1) // 2
    top = y0 + h - side - int(h * 0.04)
    sq = img[top: top + side, cx - side // 2: cx - side // 2 + side]
    hsv = cv2.cvtColor(sq, cv2.COLOR_BGR2HSV).astype(int)
    hue, sat, val = hsv[..., 0], hsv[..., 1], hsv[..., 2]
    main = (hue > 38) & (hue < 88) & (sat > 80) & (val > 40)
    trim = (hue > 132) & (hue < 168) & (sat > 70) & (val > 40)
    lum = cv2.cvtColor(sq, cv2.COLOR_BGR2GRAY).astype(np.float32)
    shade = np.full(lum.shape, 128.0, np.float32)
    for part in (main, trim):
        if part.any():
            shade[part] = np.clip(lum[part] / max(np.median(lum[part]), 1.0) * 128, 0, 255)
    small = lambda a: cv2.resize(a.astype(np.float32), (N, N), interpolation=cv2.INTER_AREA)
    rgb = cv2.resize(cv2.cvtColor(sq, cv2.COLOR_BGR2RGB), (N, N), interpolation=cv2.INTER_AREA)
    wm, wt = small(main) * 255, small(trim) * 255
    cm = small(main | trim)
    sh = small(shade * (main | trim)) / np.maximum(cm, 1e-3)
    sh[cm < 1e-3] = 128
    return np.dstack([rgb, wm, wt, sh]).clip(0, 255).astype(np.uint8)


def dress(face, colours):
    """The same recolour as staff.rs `dress`, for the preview."""
    rgb = face[..., :3].astype(np.float32)
    wm, wt = (face[..., k].astype(np.float32) / 255 for k in (3, 4))
    sh = face[..., 5].astype(np.float32)[..., None] / 128
    out = rgb * (1 - wm - wt)[..., None]
    for w, c in ((wm, colours[0]), (wt, colours[1])):
        out += w[..., None] * np.clip(np.array(c, np.float32) * (0.35 + 0.65 * sh) + 18 * (sh - 1), 0, 255)
    return out.clip(0, 255).astype(np.uint8)


def main():
    img = cv2.imread(str(SHEET), cv2.IMREAD_COLOR)
    faces = [build(img, c) for c in cells(img)]
    assert len(faces) == 40
    OUT.write_bytes(b"".join(f.tobytes() for f in faces))
    print(f"{OUT}: {len(faces)} faces of {N} x {N}, {OUT.stat().st_size} bytes")
    if len(sys.argv) > 1:
        kits = [((0xd0, 0x10, 0x20), (0xff, 0xff, 0xff)), ((0x26, 0x52, 0x8e), (0xe8, 0xe8, 0xe8)), ((0x10, 0x10, 0x10), (0xf0, 0xc8, 0x10)), ((0xf0, 0xf0, 0xf0), (0x1a, 0x7a, 0x30))]
        tiles = [np.hstack([f[..., :3]] + [dress(f, kits[(k + j) % 4]) for j in range(2)]) for k, f in enumerate(faces)]
        rows = [np.hstack(tiles[r * 5:(r + 1) * 5]) for r in range(8)]
        sheet = cv2.resize(np.vstack(rows), None, fx=2, fy=2, interpolation=cv2.INTER_NEAREST)
        cv2.imwrite(sys.argv[1], cv2.cvtColor(sheet, cv2.COLOR_RGB2BGR))


if __name__ == "__main__":
    main()
