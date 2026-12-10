"""Generate Voxie brand assets: glass floral orb + app icons + brand SVGs."""
import math
import random

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

OUT = "C:/VoxieTranscribe/ui/assets/hero-orb.png"
ICON_DIR = "C:/VoxieTranscribe/src-tauri/icons"
UI_ASSETS = "C:/VoxieTranscribe/ui/assets"
BRAND = "C:/VoxieTranscribe/brand"

random.seed(11)
np.random.seed(11)

N = 1400
CX = CY = N / 2
R = 560

canvas = Image.new("RGBA", (N, N), (0, 0, 0, 0))


# --------------------------------------------------------------------------
# flower primitives (drawn onto their own layers, then blurred for softness)
# --------------------------------------------------------------------------
def ease(t):
    return t * t * (3 - 2 * t)


def petal_layer(size, center, radius, color, count, squash=0.55, rot=0.0, ring=0.0):
    """Ring of soft petals around a center."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = center
    for i in range(count):
        a = rot + i * (2 * math.pi / count)
        px = cx + math.cos(a) * radius * (1 - ring * 0.55)
        py = cy + math.sin(a) * radius * (1 - ring * 0.55)
        w = radius * 0.62
        h = radius * 0.42 * (1 - ring * 0.35)
        box = [px - w, py - h, px + w, py + h]
        c = tuple(int(v) for v in color)
        d.ellipse(box, fill=c + (235,))
    return img.rotate(math.degrees(rot) * 0, center=center)


def rose(size, center, radius, palette):
    """Spiral rose: concentric offset rings of rounded petals."""
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = center
    rings = 7
    for k in range(rings, 0, -1):
        t = k / rings
        col = palette[min(len(palette) - 1, int((1 - t) * len(palette)))]
        rr = radius * t
        petals = max(3, int(3 + (1 - t) * 8))
        rot = (k * 0.6)
        for i in range(petals):
            a = rot + i * (2 * math.pi / petals)
            px = cx + math.cos(a) * rr * 0.52
            py = cy + math.sin(a) * rr * 0.52
            w = rr * 0.66
            h = rr * 0.5
            d.ellipse([px - w, py - h, px + w, py + h], fill=col + (225,))
    d.ellipse([cx - radius * 0.16, cy - radius * 0.16, cx + radius * 0.16, cy + radius * 0.16],
              fill=palette[-1] + (235,))
    return img


def ranunculus(size, center, radius, color):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = center
    rings = 5
    for k in range(rings, 0, -1):
        t = k / rings
        rr = radius * t
        count = max(4, int(6 + (1 - t) * 10))
        for i in range(count):
            a = k * 0.35 + i * (2 * math.pi / count)
            px = cx + math.cos(a) * rr * 0.55
            py = cy + math.sin(a) * rr * 0.55
            w = rr * 0.5
            h = rr * 0.36
            c = tuple(min(255, int(v + 16 * (1 - t))) for v in color)
            d.ellipse([px - w, py - h, px + w, py + h], fill=c + (215,))
    return img


def iris_petals(size, center, radius, color):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = center
    for i, a in enumerate([-0.6, 0.2, 1.1, 1.9, 2.7, 3.6, 4.4, 5.2]):
        w = radius * (0.42 if i % 2 else 0.55)
        h = radius * (0.95 if i % 2 else 0.7)
        px = cx + math.cos(a) * radius * 0.28
        py = cy + math.sin(a) * radius * 0.28
        img2 = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        d2 = ImageDraw.Draw(img2)
        d2.ellipse([px - w, py - h, px + w, py + h], fill=color + (200,))
        img = Image.alpha_composite(img, img2.rotate(i * 22, center=center))
    return img


def leaf(size, center, length, width, color, angle):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    cx, cy = center
    w, h = length, width
    d.ellipse([cx - w, cy - h, cx + w, cy + h], fill=color + (170,))
    return img.rotate(angle, center=center)


# --------------------------------------------------------------------------
# inner bouquet (kept inside the sphere)
# --------------------------------------------------------------------------
S = N
inner = Image.new("RGBA", (S, S), (0, 0, 0, 0))

# greenery base
for (dx, dy, ln, wd, ang) in [(-150, 150, 210, 60, 35), (90, 190, 240, 55, -30),
                             (200, 60, 190, 46, -70), (-230, 20, 170, 42, 60),
                             (10, -60, 150, 34, 100)]:
    inner = Image.alpha_composite(inner, leaf(S, (CX + dx, CY + dy), ln, wd, (138, 154, 120), ang))

inner = Image.alpha_composite(inner, iris_petals(S, (CX - 30, CY + 70), 190, (196, 178, 214)))
inner = Image.alpha_composite(inner, iris_petals(S, (CX + 120, CY - 100), 130, (186, 162, 208)))
inner = Image.alpha_composite(inner, ranunculus(S, (CX + 90, CY + 120), 150, (232, 196, 202)))
inner = Image.alpha_composite(inner, ranunculus(S, (CX - 160, CY - 150), 110, (240, 208, 214)))
inner = Image.alpha_composite(inner, rose(S, (CX - 150, CY - 40), 150, [(214, 106, 60), (226, 130, 78), (236, 152, 96), (246, 178, 118), (250, 200, 150)]))
inner = Image.alpha_composite(inner, rose(S, (CX + 40, CY - 180), 95, [(206, 112, 134), (222, 140, 158), (238, 168, 182), (246, 192, 200)]))
inner = Image.alpha_composite(inner, rose(S, (CX - 40, CY + 230), 80, [(188, 150, 190), (204, 170, 204), (222, 194, 218), (236, 216, 230)]))

# baby's breath
d = ImageDraw.Draw(inner)
for _ in range(90):
    a = random.uniform(0, 2 * math.pi)
    rr = random.uniform(150, 360)
    px = CX + math.cos(a) * rr * 0.9
    py = CY + math.sin(a) * rr
    r = random.uniform(3, 7)
    d.ellipse([px - r, py - r, px + r, py + r], fill=(252, 250, 246, random.randint(140, 210)))

inner = inner.filter(ImageFilter.GaussianBlur(6))

# circular mask so the bouquet stays inside the glass
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).ellipse([CX - R + 40, CY - R + 40, CX + R - 40, CY + R - 40], fill=255)
mask = mask.filter(ImageFilter.GaussianBlur(30))
inner.putalpha(Image.composite(inner.getchannel("A"), Image.new("L", (S, S), 0), mask))

# --------------------------------------------------------------------------
# glass sphere shading
# --------------------------------------------------------------------------
yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)
px = (xx - CX) / R
py = (yy - CY) / R
r = np.sqrt(px * px + py * py)

def smooth(e0, e1, x):
    t = np.clip((x - e0) / (e1 - e0), 0, 1)
    return t * t * (3 - 2 * t)

# milky glass body
glass_a = 1 - smooth(0.965, 1.0, r)
body = np.zeros((N, N, 3), np.float32)
body[..., 0] = 1.0
body[..., 1] = 1.0
body[..., 2] = 0.995
# slight cool tint at lower edge
grad = np.clip((py + 1) / 2, 0, 1)
body[..., 2] -= 0.012 * grad
body[..., 1] -= 0.006 * grad

glass_alpha = glass_a * 0.20

# rim light (top-left bright, bottom subtle)
rim = smooth(0.93, 0.995, r) * (1 - smooth(0.995, 1.004, r))
rim_w = np.clip((-px * 0.5 - py * 0.6 + 0.6) / 1.2, 0, 1) ** 1.4
rim_col = np.stack([rim * rim_w * 0.95, rim * rim_w * 0.95, rim * rim_w * 0.90], -1)

# big specular highlight top-left
s1 = np.exp(-(((px + 0.38) / 0.22) ** 2 + ((py + 0.42) / 0.16) ** 2) * 1.8)
# small glint bottom-right
s2 = np.exp(-(((px - 0.42) / 0.10) ** 2 + ((py - 0.36) / 0.08) ** 2))
spec = np.stack([s1 * 0.85 + s2 * 0.5, s1 * 0.85 + s2 * 0.5, s1 * 0.82 + s2 * 0.5], -1) * glass_a[..., None]

# soft inner caustic glow near bottom
g = np.exp(-(((px + 0.05) / 0.55) ** 2 + ((py - 0.62) / 0.28) ** 2) * 1.6)
caustic = np.stack([g * 0.10, g * 0.16, g * 0.14], -1) * glass_a[..., None]

glass_rgb = body * glass_alpha[..., None] + rim_col + spec + caustic
glass_a_full = np.clip(glass_alpha + rim[..., None].squeeze() * rim_w * 0.85 + s1 * 0.5 + s2 * 0.4 + g * 0.15, 0, 1)

glass_img = Image.fromarray(
    np.dstack([np.clip(glass_rgb, 0, 1) * 255, glass_a_full * 255]).astype(np.uint8), "RGBA")

# compose: inner bouquet, then glass over it
orb = Image.alpha_composite(inner, glass_img)

# floating petals outside the sphere
floaters = Image.new("RGBA", (S, S), (0, 0, 0, 0))
fd = ImageDraw.Draw(floaters)
for (ang, dist, rad, col) in [(0.5, 640, 26, (240, 176, 150)), (2.4, 660, 20, (216, 186, 224)),
                             (4.1, 620, 24, (236, 200, 206)), (5.4, 680, 16, (206, 190, 160))]:
    px_, py_ = CX + math.cos(ang) * dist, CY + math.sin(ang) * dist
    fd.ellipse([px_ - rad, py_ - rad * 0.6, px_ + rad, py_ + rad * 0.6], fill=col + (200,))
floaters = floaters.filter(ImageFilter.GaussianBlur(3))

canvas = Image.alpha_composite(canvas, floaters)
canvas = Image.alpha_composite(canvas, orb)

# very subtle outer halo
halo = Image.new("RGBA", (S, S), (0, 0, 0, 0))
hd = ImageDraw.Draw(halo)
hd.ellipse([CX - R - 30, CY - R - 30, CX + R + 30, CY + R + 30], outline=(255, 170, 130, 26), width=40)
halo = halo.filter(ImageFilter.GaussianBlur(36))
canvas = Image.alpha_composite(halo, canvas)

canvas.save(OUT, optimize=True)
print("saved", OUT)


# --------------------------------------------------------------------------
# icons: black rounded square, orange 6-petal flower, cream center
# --------------------------------------------------------------------------
def flower_mark(size, tile=True):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    if tile:
        d.rounded_rectangle([0, 0, size - 1, size - 1], radius=int(size * 0.22), fill=(20, 20, 20, 255))
    cx = cy = size / 2
    s = size * (0.30 if tile else 0.46)
    for i in range(6):
        a = -math.pi / 2 + i * math.pi / 3
        px_, py_ = cx + math.cos(a) * s * 0.58, cy + math.sin(a) * s * 0.58
        w, h = s * 0.46, s * 0.30
        petal = Image.new("RGBA", (size, size), (0, 0, 0, 0))
        pd = ImageDraw.Draw(petal)
        pd.ellipse([px_ - w, py_ - h, px_ + w, py_ + h], fill=(255, 107, 44, 255))
        petal = petal.rotate(math.degrees(a) + 90, center=(px_, py_))
        img = Image.alpha_composite(img, petal)
    r = s * 0.20
    d = ImageDraw.Draw(img)
    d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=(250, 244, 232, 255))
    return img


icon = flower_mark(1024)
icon.save(ICON_DIR + "/icon.png")
for sz in (256, 128, 32):
    icon.resize((sz, sz), Image.LANCZOS).save(ICON_DIR + f"/{sz}x{sz}.png")
icon.resize((256, 256), Image.LANCZOS).save(UI_ASSETS + "/icon-256.png")
icon.resize((128, 128), Image.LANCZOS).save(UI_ASSETS + "/icon-128.png")
icon.resize((256, 256), Image.LANCZOS).save(
    ICON_DIR + "/icon.ico",
    sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
)
print("icons saved")

# brand SVGs
flower_svg = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
  <g fill="#FF6B2C">
    {petals}
  </g>
  <circle cx="256" cy="256" r="34" fill="#FAF4E8"/>
</svg>
"""
petals = []
for i in range(6):
    a = -90 + i * 60
    petals.append(
        f'<ellipse cx="256" cy="150" rx="74" ry="108" transform="rotate({a} 256 256)"/>'
    )
open(BRAND + "/logo-mark.svg", "w", encoding="utf-8").write(flower_svg.format(petals="\n    ".join(petals)))
open(UI_ASSETS + "/flower-mark.svg", "w", encoding="utf-8").write(flower_svg.format(petals="\n    ".join(petals)))
print("brand svg saved")
