"""Genera assets/icon.ico (PNG 256 embebido) y assets/icon_64.rgba con el logo del árbol de pasivas."""
import math, struct, zlib

def render(size, ss=3):
    n = size * ss
    c = n / 2
    nodes = [(0, 0, 0.085)]  # centro
    for k in range(6):
        a = math.radians(60 * k - 90)
        nodes.append((math.cos(a) * 0.62, math.sin(a) * 0.62, 0.075))
    gold = (214, 175, 52)
    bg = (24, 18, 38)
    def px(x, y):
        u, v = (x - c) / (n / 2), (y - c) / (n / 2)
        # cuadrado redondeado
        r = 0.34; ax, ay = abs(u), abs(v)
        qx, qy = max(ax - (1 - r), 0), max(ay - (1 - r), 0)
        if math.hypot(qx, qy) > r:
            return (0, 0, 0, 0)
        d = math.hypot(u, v)
        col = bg
        if abs(d - 0.62) < 0.022 or abs(d - 0.93) < 0.02:   # anillos
            col = (120, 96, 36)
        for k in range(6):  # radios
            a = math.radians(60 * k - 90)
            dx, dy = math.cos(a), math.sin(a)
            t = u * dx + v * dy
            if 0 <= t <= 0.62 and abs(-u * dy + v * dx) < 0.028:
                col = gold
        for (nx, ny, nr) in nodes:
            dd = math.hypot(u - nx, v - ny)
            if dd < nr:
                col = (255, 226, 130) if dd < nr * 0.45 else gold
            elif dd < nr * 1.25:
                col = bg
        return (*col, 255)
    out = []
    for y in range(size):
        row = []
        for x in range(size):
            acc = [0, 0, 0, 0]
            for j in range(ss):
                for i in range(ss):
                    p = px(x * ss + i + 0.5, y * ss + j + 0.5)
                    a = p[3]
                    acc[0] += p[0] * a; acc[1] += p[1] * a; acc[2] += p[2] * a; acc[3] += a
            if acc[3] == 0:
                row.append((0, 0, 0, 0))
            else:
                row.append((acc[0] // acc[3], acc[1] // acc[3], acc[2] // acc[3], acc[3] // (ss * ss)))
        out.append(row)
    return out

def png(img):
    h, w = len(img), len(img[0])
    raw = b"".join(b"\x00" + bytes(v for p in row for v in p) for row in img)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")

big = png(render(256))
open("assets/icon.png", "wb").write(big)
ico = struct.pack("<HHH", 0, 1, 1) + struct.pack("<BBBBHHII", 0, 0, 0, 0, 1, 32, len(big), 22) + big
open("assets/icon.ico", "wb").write(ico)
small = render(64)
open("assets/icon_64.rgba", "wb").write(bytes(v for row in small for p in row for v in p))
print("ok", len(big))
