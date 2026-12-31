# cuts what film.ps1 made into the clips of the README: cut.py <film folder> <docs folder> [more, for what more.ps1 plays]
import subprocess, sys, os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

src, out = sys.argv[1:3]
more = sys.argv[3:] == ['more']
slow, fps, W, H = 4, 15, 1920, 1080
marks = {n: float(t) for t, n in (l.split() for l in open(f'{src}/marks.txt', encoding='utf-8-sig') if l.strip())}
path = np.array([[float(v) for v in l.split()] for l in open(f'{src}/path.txt') if l.strip()])

def frames(a, b):
    p = subprocess.Popen(['ffmpeg', '-v', 'quiet', '-i', f'{src}/raw.mkv', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], stdout=subprocess.PIPE)
    i = 0
    while i < b:
        d = p.stdout.read(W * H * 3)
        if len(d) < W * H * 3:
            break
        if i >= a:
            yield i, np.frombuffer(d, np.uint8).reshape(H, W, 3)
        i += 1
    p.stdout.close()
    p.wait()

# the lamp in the corner says how far the film is behind the clock
first = next(i for i, f in frames(0, 200) if f[60, 60].min() > 250)
lag = marks['flash'] - first / fps

def arrow(z):
    k = 8
    s = int(34 * z * k)
    pts = [(0, 0), (0, 17.2), (4.1, 13.4), (6.9, 19.8), (9.6, 18.6), (6.9, 12.4), (12.3, 12.4)]
    p = [((x + 5) * z * k, (y + 4) * z * k) for x, y in pts]
    m = Image.new('L', (s, s), 0)
    ImageDraw.Draw(m).polygon(p, fill=255)
    m = m.filter(ImageFilter.GaussianBlur(k * .3))
    ring = Image.new('L', (s, s), 0)
    ImageDraw.Draw(ring).line(p + p[:2], fill=255, width=int(2.4 * z * k), joint='curve')
    ImageDraw.Draw(ring).polygon(p, fill=255)
    shade = Image.new('L', (s, s), 0)
    shade.paste(ring, (0, int(1.6 * k)))
    shade = shade.filter(ImageFilter.GaussianBlur(2.2 * k)).point(lambda v: int(v * .4))
    im = Image.new('RGBA', (s, s), (0, 0, 0, 0))
    im.putalpha(shade)
    im.alpha_composite(Image.merge('RGBA', [ring.point(lambda v: 0)] * 3 + [ring]))
    im.alpha_composite(Image.merge('RGBA', [m.point(lambda v: 255)] * 3 + [m]))
    n = int(34 * z)
    return im.resize((n, n), Image.LANCZOS), 5 * z, 4 * z

up, down = arrow(1.25), arrow(1.12)

def clip(name, a, b, box, width, every=2, q=84, still=False):
    x, y, w, h = box
    dur = []
    pics = []
    for i, f in frames(int((marks[a] if isinstance(a, str) else a) * fps - lag * fps), int((marks[b] if isinstance(b, str) else b) * fps - lag * fps)):
        if (i % every):
            continue
        im = Image.fromarray(f[y:y + h, x:x + w])
        t = i / fps + lag
        cx, cy = (np.interp(t, path[:, 0], path[:, c]) for c in (1, 2))
        held = path[max(np.searchsorted(path[:, 0], t) - 1, 0), 3]
        c, ox, oy = down if held else up
        im.paste(c, (int(round(cx - x - ox)), int(round(cy - y - oy))), c)
        pics.append(im.resize((width, round(h * width / w)), Image.LANCZOS))
    ms = 1000 * every / fps / slow
    at = [round(ms * k) for k in range(len(pics) + 1)]
    pics[0].save(f'{out}/{name}.webp', save_all=True, append_images=pics[1:], duration=[b - a for a, b in zip(at, at[1:])], loop=0, quality=q, method=4, minimize_size=False, kmax=60)
    print(name, len(pics), 'frames', round(at[-1] / 1000, 1), 's', os.path.getsize(f'{out}/{name}.webp') // 1024, 'KB')

if __name__ == '__main__':
    os.makedirs(out, exist_ok=True)
    print('lag', lag)
    if more:
        for n, y in ('float', 250), ('ext', 600), ('isle', 0):
            clip(n, n, n + '-end', (620, y, 680, 480), 480)
        clip('pick', 'pick', 'pick-end', (560, 260, 800, 600), 560)
        Image.open(f'{src}/tasks.png').crop((560, 210, 1360, 810)).resize((1120, 840), Image.LANCZOS).save(f'{out}/tasks.webp', quality=86)
        sys.exit()
    wide = (400, 215, 1120, 660)
    clip('demo', 'start', 'end', wide, 1000)
    near = (640, 240, 640, 380)
    clip('move', 'move', 'size', (640, 235, 860, 510), 560)
    clip('size', 'size', 'icon', near, 560)
    clip('search', 'search', 'tabs', near, 560)
    clip('shake', 'shake', 'looks', (590, 235, 640, 380), 560)
    clip('looks', 'looks', 'end', wide, 560)
