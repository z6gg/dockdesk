# the icons of apps that don't exist, for the film: icons.py <folder>
import os, sys
from PIL import Image, ImageDraw, ImageFont

apps = {
    'Mail': (0xE715, '#4aa8ff', '#1f5fe0'), 'Photos': (0xE91B, '#ffb347', '#f2557a'), 'Music': (0xEC4F, '#ff6a88', '#d9275d'),
    'Calendar': (0xE787, '#ff7b6b', '#e03e3e'), 'Maps': (0xE707, '#5fd38a', '#1c9a6c'), 'Camera': (0xE722, '#8f98a8', '#4b5262'),
    'Messages': (0xE8BD, '#6fe08a', '#23b04f'), 'Movies': (0xE8B2, '#9a7bff', '#5b38d6'), 'Games': (0xE7FC, '#b26bff', '#7a2fe0'),
    'Notes': (0xE70B, '#ffd65c', '#f0a020'), 'Terminal': (0xE756, '#4a4f5e', '#1e212b'), 'Browser': (0xE774, '#45c8f0', '#1a7fd0'),
    'Books': (0xE82D, '#ffa463', '#e0662a'), 'Paint': (0xE790, '#ff8ad0', '#c93fa0'), 'Clock': (0xE917, '#5a6072', '#2a2e3b'),
    'Weather': (0xE706, '#6cc6ff', '#2f7fe8'), 'Calculator': (0xE8EF, '#7c8496', '#454b5a'), 'Cloud': (0xE753, '#7fb6ff', '#4a7bf0'),
}
out = sys.argv[1]
os.makedirs(out, exist_ok=True)
face = next(p for p in (r'C:\Windows\Fonts\SegoeIcons.ttf', r'C:\Windows\Fonts\segmdl2.ttf') if os.path.exists(p))
n = 1024
ramp = Image.linear_gradient('L').resize((n, n))
for name, (glyph, a, b) in apps.items():
    mask = Image.new('L', (n, n), 0)
    ImageDraw.Draw(mask).rounded_rectangle((40, 40, n - 41, n - 41), 220, fill=255)
    im = Image.composite(Image.new('RGB', (n, n), b), Image.new('RGB', (n, n), a), ramp)
    d = ImageDraw.Draw(im)
    d.text((n / 2, n / 2), chr(glyph), font=ImageFont.truetype(face, 500), fill='white', anchor='mm')
    im.putalpha(mask)
    im.resize((256, 256), Image.LANCZOS).save(os.path.join(out, name + '.ico'), sizes=[(s, s) for s in (16, 32, 48, 64, 96, 128, 256)])
