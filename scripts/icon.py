# python scripts/icon.py: draws every app icon from the mark in src/line.tsx (the letter π). Needs Pillow.
import math, os, sys
from PIL import Image, ImageDraw, ImageFilter

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
TILE, INK, BLUE = (30, 30, 30), (240, 240, 240), (76, 157, 255)

def cubic(a, b, c, d):
    return [tuple((1-t)**3*p + 3*(1-t)**2*t*q + 3*(1-t)*t*t*r + t**3*s for p, q, r, s in zip(a, b, c, d)) for t in (i/60 for i in range(61))]
def arc(a, b, r):
    # The short way round, turning left, as `A3 3 0 0 0` does.
    mx, my, dx, dy = (a[0]+b[0])/2, (a[1]+b[1])/2, b[0]-a[0], b[1]-a[1]
    d = math.hypot(dx, dy); h = math.sqrt(max(0, r*r - d*d/4))
    cx, cy = mx + dy/d*h, my - dx/d*h
    s, e = math.atan2(a[1]-cy, a[0]-cx), math.atan2(b[1]-cy, b[0]-cx)
    while e > s: e -= 2*math.pi
    return [(cx + r*math.cos(s+(e-s)*i/60), cy + r*math.sin(s+(e-s)*i/60)) for i in range(61)]
def line(a, b): return [tuple(p + (q-p)*i/60 for p, q in zip(a, b)) for i in range(61)]
STROKES = [cubic((0, -8.4), (.8, -9.6), (1.6, -10), (3, -10)) + line((3, -10), (15, -10)),
           line((4.6, -10), (4.6, -4)) + cubic((4.6, -4), (4.6, -2), (3.8, -.8), (2.6, 0)),
           line((10.8, -10), (10.8, -3)) + arc((10.8, -3), (14.6, -.6), 3)]

def hue(f):
    t = max(0, min(1, (f - .46)/.21)) # blue gathers in the tail
    return tuple(round(a+(b-a)*t) for a, b in zip(INK, BLUE))

def mark(size, scale, width, dots):
    """The letter as a mask in white, with the share of blue in each place."""
    S = size*4
    k = S*scale/18.6
    at = lambda p: (S/2 + (p[0]-7.45)*k, S/2 + (p[1]+5)*k)
    solid = Image.new('L', (S, S))
    d = ImageDraw.Draw(solid)
    r = width*k/2
    for s in STROKES:
        for a, b in zip(s, s[1:]):
            for i in range(4):
                x, y = at((a[0]+(b[0]-a[0])*i/4, a[1]+(b[1]-a[1])*i/4)); d.ellipse((x-r, y-r, x+r, y+r), fill=255)
    out = Image.new('RGBA', (S, S))
    if not dots:
        small = Image.new('RGB', (64, 64))
        small.putdata([hue((x+y)/128) for y in range(64) for x in range(64)])
        out.paste(small.resize((S, S), Image.BILINEAR), (0, 0), solid)
        return out.resize((size, size), Image.LANCZOS)
    step = k*18.6/dots
    soft = solid.filter(ImageFilter.GaussianBlur(step*.42)).load()
    d = ImageDraw.Draw(out)
    n = int(S/step/2)+1
    for j in range(-n, n+1):
        for i in range(-n, n+1):
            x, y = S/2+i*step, S/2+j*step
            if not (0 <= x < S and 0 <= y < S): continue
            v = soft[int(x), int(y)]/255
            if v < .22: continue
            q = step*.5*min(1.02, .28+v*.82)
            d.ellipse((x-q, y-q, x+q, y+q), fill=hue((x+y)/S/2)+(255,))
    return out.resize((size, size), Image.LANCZOS)

def tile(size, shape, dots=None):
    S = size*4
    m = Image.new('L', (S, S)); d = ImageDraw.Draw(m)
    edge = S*.03 if size >= 48 else 0
    if shape == 'round': d.ellipse((edge, edge, S-edge, S-edge), fill=255)
    else: d.rounded_rectangle((edge, edge, S-edge, S-edge), S*.23, fill=255)
    out = Image.new('RGBA', (size, size)); out.paste(TILE+(255,), (0, 0, size, size), m.resize((size, size), Image.LANCZOS))
    # Small ones are drawn whole: dots would blur.
    dots = dots if dots is not None else 16 if size >= 96 else 0
    out.alpha_composite(mark(size, .62 if shape == 'round' else .68 if size >= 48 else .8, 3 if dots else 2.9, dots))
    return out

if __name__ == '__main__':
    if len(sys.argv) > 1:
        W = Image.new('RGBA', (1240, 560), (110, 110, 110, 255))
        for i, dots in enumerate((0, 13, 16)): W.alpha_composite(tile(360, 'square', dots), (20+i*380, 20))
        x = 20
        for s in (16, 24, 32, 48, 64, 128): W.alpha_composite(tile(s, 'square'), (x, 410)); x += s+20
        W.alpha_composite(tile(128, 'round'), (x, 410))
        W.save(sys.argv[1]); sys.exit()
    I = lambda *p: os.path.join(ROOT, 'src-tauri', 'icons', *p)
    for name, s in (('32x32', 32), ('64x64', 64), ('128x128', 128), ('128x128@2x', 256), ('icon', 512)): tile(s, 'square').save(I(name+'.png'))
    sizes = (16, 24, 32, 48, 64, 256)
    tile(256, 'square').save(I('icon.ico'), sizes=[(s, s) for s in sizes], append_images=[tile(s, 'square') for s in sizes[:-1]])
    tile(256, 'square').save(os.path.join(ROOT, 'public', 'icon.png'))
    for name, s in (('mdpi', 48), ('hdpi', 72), ('xhdpi', 96), ('xxhdpi', 144), ('xxxhdpi', 192)):
        folder = 'mipmap-'+name
        tile(s, 'square').save(I('android', folder, 'ic_launcher.png'))
        tile(s, 'round').save(I('android', folder, 'ic_launcher_round.png'))
        # The phone cuts its own shape out of the middle two thirds.
        mark(s*108//48, .4, 3, 16).save(I('android', folder, 'ic_launcher_foreground.png'))
