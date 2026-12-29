# draws dockdesk.ico: two docks at a right angle on a dark tile
import struct, sys
from PIL import Image, ImageChops, ImageDraw, ImageFilter

def draw(n):
    k = 8 if n > 64 else 16
    s = n * k
    # small sizes sit on whole pixels, or the edges blur
    q = (lambda v: round(v * n) * k) if n <= 64 else (lambda v: round(v * s))
    lo, t, gap = q(.175), max(q(.19), 3 * k), max(q(.065), k)
    hi = s - lo
    ramp = Image.linear_gradient('L').resize((s, s))
    fade = lambda a, b: Image.composite(Image.new('RGB', (s, s), b), Image.new('RGB', (s, s), a), ramp)
    def shape(*boxes):
        m = Image.new('L', (s, s), 0)
        for b, r in boxes:
            ImageDraw.Draw(m).rounded_rectangle(b, r, fill=255)
        return m
    tile = shape(((s * .02, s * .02, s * .98 - 1, s * .98 - 1), s * .225))
    im = fade((58, 58, 66), (17, 17, 20))
    if n > 24:
        # light from above: a thin edge, and a soft glow behind the docks
        e = s * .02 + max(s * .006, k * .7)
        rim = ImageChops.subtract(tile, shape(((e, e, s - e - 1, s - e - 1), s * .225 - (e - s * .02))))
        im.paste((255, 255, 255), (0, 0), ImageChops.multiply(rim, ramp.point(lambda v: 70 - v // 4)))
        glow = shape(((lo, lo, hi, hi), t)).filter(ImageFilter.GaussianBlur(s * .13)).point(lambda v: v // 14)
        im.paste((255, 255, 255), (0, 0), glow)
    r = t * .42
    a = ((lo, lo, hi - 1, lo + t - 1), r)
    b = ((lo, lo + t + gap, lo + t - 1, hi - 1), r)
    if n > 24:
        sh = ImageChops.offset(shape(a, b), 0, round(s * .018)).filter(ImageFilter.GaussianBlur(s * .022))
        im.paste((0, 0, 0), (0, 0), sh.point(lambda v: v // 2))
    im.paste(fade((255, 255, 255), (208, 208, 218)), (0, 0), shape(a))
    im.paste(fade((190, 190, 203), (128, 128, 142)), (0, 0), shape(b))
    im.putalpha(tile)
    return im.resize((n, n), Image.BOX if n <= 64 else Image.LANCZOS)

head, body = b'', b''
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
for n in sizes:
    im = draw(n)
    mask = (n + 31) // 32 * 4 * n
    px = im.transpose(Image.FLIP_TOP_BOTTOM).tobytes('raw', 'BGRA')
    dib = struct.pack('<IiiHHIIiiII', 40, n, n * 2, 1, 32, 0, 0, 0, 0, 0, 0) + px + bytes(mask)
    head += struct.pack('<BBBBHHII', n % 256, n % 256, 0, 0, 1, 32, len(dib), 6 + 16 * len(sizes) + len(body))
    body += dib
open(sys.argv[1], 'wb').write(struct.pack('<HHH', 0, 1, len(sizes)) + head + body)
if len(sys.argv) > 2:
    c = Image.new('RGB', (560, 270), (110, 110, 120))
    x = 6
    for n in (256, 48, 32, 24, 20, 16):
        i = draw(n); c.paste(i, (x, 6), i); c.paste(i.resize((n * 2, n * 2), 0) if n < 48 else i, (x, 70 if n < 256 else 6), i.resize((n * 2, n * 2), 0) if n < 48 else i); x += max(n * (2 if n < 48 else 1), 20) + 8
    c.save(sys.argv[2])
