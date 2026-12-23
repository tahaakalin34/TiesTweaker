"""Draws the exe icon: a bow tie made of ruler lines, its knot lit. Same shape as ui/js/mark.js. Run: python app/icons/make_icon.py"""
import math, pathlib, struct, zlib
BG, LINE, KNOT = (5, 6, 8), (255, 255, 255), (76, 130, 255)
def color(x, y, small):
    """Colour at a point of the unit square, or None outside the tile. Small sizes get fewer, thicker lines."""
    qx, qy = abs(x - .5) - .28, abs(y - .5) - .28
    if math.hypot(max(qx, 0), max(qy, 0)) + min(max(qx, qy), 0) > .22: return None
    k = .94 if small else .82
    u, v = 16 - abs((x - .5) * 32 / k), abs((y - .5) * 32 / k)  # u: from the outer edge of a wing to the middle
    if u > 13.9: return KNOT if v < 5.2 else BG
    first, step, width, count = (2, 3.8, 2.3, 3) if small else (2, 2.9, 1.9, 4)
    i = math.floor((u - first) / step)
    if 0 <= i < count and u - first - i * step < width and v < 4 + 6.4 * max(0, (12.6 - u) / 10.6) ** 1.25: return LINE
    return BG
def png(n, ss=4):
    rows = []
    for y in range(n):
        row = b"\0"
        for x in range(n):
            hits = [c for j in range(ss) for i in range(ss) if (c := color((x + (i + .5) / ss) / n, (y + (j + .5) / ss) / n, n <= 24))]
            row += bytes([*(sum(c[k] for c in hits) // len(hits) for k in range(3)), 255 * len(hits) // ss ** 2]) if hits else b"\0\0\0\0"
        rows.append(row)
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
sizes = [16, 24, 32, 48, 64, 128, 256]
imgs = [png(n) for n in sizes]
off, head = 6 + 16 * len(sizes), struct.pack("<HHH", 0, 1, len(sizes))
for n, d in zip(sizes, imgs):
    head += struct.pack("<BBBBHHII", n % 256, n % 256, 0, 0, 1, 32, len(d), off)
    off += len(d)
here = pathlib.Path(__file__)
here.with_name("icon.ico").write_bytes(head + b"".join(imgs))
here.with_name("icon.png").write_bytes(imgs[-1])
