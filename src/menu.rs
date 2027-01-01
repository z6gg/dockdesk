// the context menu, for the dock, the task manager and the tray icon
use crate::anim::*;
use crate::desk;
use crate::gfx::*;
use crate::ui::*;
use crate::{Cmd, Cx};
use windows::core::Result;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::*;

const ROW: f32 = 32.0;
const SEP: f32 = 9.0;
const PAD: f32 = 6.0;

#[derive(Clone)]
pub struct Entry {
    pub label: String,
    glyph: &'static str,
    cmd: Cmd,
    pub kids: Vec<Entry>,
    tick: bool,
    // a switch, or one of several to choose from: the menu stays open
    flip: bool,
    one: bool,
    red: bool,
    pub sep: bool,
}

impl Entry {
    pub fn new(label: &str, glyph: &'static str, cmd: Cmd) -> Self {
        Self { label: label.into(), glyph, cmd, kids: vec![], tick: false, flip: false, one: false, red: false, sep: false }
    }
    pub fn line() -> Self {
        Self { sep: true, ..Self::new("", "", Cmd::Nothing) }
    }
    pub fn kids(mut self, k: Vec<Entry>) -> Self {
        self.kids = k;
        self
    }
    pub fn tick(mut self, on: bool) -> Self {
        self.tick = on;
        self
    }
    pub fn flip(mut self, on: bool) -> Self {
        (self.tick, self.flip) = (on, true);
        self
    }
    pub fn one(mut self, on: bool) -> Self {
        (self.tick, self.one) = (on, true);
        self
    }
    pub fn red(mut self) -> Self {
        self.red = true;
        self
    }
    fn h(&self) -> f32 {
        if self.sep {
            SEP
        } else {
            ROW
        }
    }
}

// one sheet of rows: the menu itself, or what extends out of one of its rows
struct Page {
    es: Vec<Entry>,
    w: f32,
    h: f32,
    hov: Option<usize>,
    hy: Sp,
    ha: Sp,
    ticks: Vec<Sp>,
}

impl Page {
    fn new(g: &Gfx, es: Vec<Entry>) -> Self {
        let w = es.iter().map(|e| g.width(&e.label, 13.0, 400) + if e.glyph.is_empty() { 16.0 } else { 42.0 }).fold(0.0, f32::max) + 42.0;
        let h = es.iter().map(|e| e.h()).sum::<f32>() + 2.0 * PAD;
        let ticks = es.iter().map(|e| Sp::at(e.tick as u8 as f32)).collect();
        Self { es, w: w.clamp(150.0, 340.0).ceil(), h, hov: None, hy: Sp::default(), ha: Sp::default(), ticks }
    }
    fn top(&self, i: usize) -> f32 {
        self.es[..i].iter().map(|e| e.h()).sum()
    }
    fn at(&self, a: R, mx: f32, my: f32) -> Option<usize> {
        let mut y = a.y + PAD;
        for (i, e) in self.es.iter().enumerate() {
            if !e.sep && r(a.x, y, a.w, e.h()).has(mx, my) {
                return Some(i);
            }
            y += e.h();
        }
        None
    }
    fn step(&mut self, dt: f32) -> bool {
        if let Some(i) = self.hov {
            self.hy.to = self.top(i);
            if self.ha.x < 0.05 {
                self.hy.set(self.hy.to);
            }
        }
        self.ha.to = self.hov.is_some() as u8 as f32;
        let mut mv = self.hy.step(dt, 38.0) | self.ha.step(dt, 32.0);
        for (t, e) in self.ticks.iter_mut().zip(&self.es) {
            t.to = e.tick as u8 as f32;
            mv |= t.step(dt, 34.0);
        }
        mv
    }
    fn next(&self, d: usize) -> Option<usize> {
        let n = self.es.len();
        let mut i = self.hov.unwrap_or(if d == 1 { n - 1 } else { 0 });
        for _ in 0..n {
            i = (i + d) % n;
            if !self.es[i].sep {
                break;
            }
        }
        Some(i)
    }
    // t: how far its rows have come in
    fn draw(&self, g: &Gfx, p: &Pal, a: R, ir: f32, t: f32, o: f32, held: Option<usize>) {
        let y0 = a.y + PAD;
        g.fill(r(a.x + PAD, y0 + self.hy.x, a.w - 2.0 * PAD, ROW), ir, alpha(p.hover, self.ha.x * 1.3 * o));
        let mut y = y0;
        for (i, e) in self.es.iter().enumerate() {
            let k = ((t - 0.01 - i as f32 * 0.008) / 0.12).clamp(0.0, 1.0);
            let k = 1.0 - (1.0 - k) * (1.0 - k);
            let (op, y1) = (k * o, y + (1.0 - k) * 6.0);
            if e.sep {
                g.fill(r(a.x + PAD + 8.0, y1 + SEP / 2.0 - 0.5, a.w - 2.0 * PAD - 16.0, 1.0), 0.0, alpha(p.line, op));
            } else {
                if held == Some(i) && self.hov != Some(i) {
                    g.fill(r(a.x + PAD, y1, a.w - 2.0 * PAD, ROW), ir, alpha(p.hover, op));
                }
                let x = if e.glyph.is_empty() { a.x + 16.0 } else { a.x + 42.0 };
                g.glyph(e.glyph, r(a.x + PAD + 4.0, y1, 28.0, ROW), 14.0, alpha(if e.red { p.red } else { p.sub }, op));
                g.text(&e.label, r(x, y1, a.right() - 36.0 - x, ROW), 13.0, 400, alpha(if e.red { p.red } else { p.text }, op), Al::L);
                let end = r(a.right() - PAD - 30.0, y1, 28.0, ROW);
                g.glyph("\u{E73E}", end, 12.0, alpha(p.acc, op * self.ticks[i].x.clamp(0.0, 1.0)));
                if !e.kids.is_empty() {
                    g.glyph("\u{E76C}", end, 10.0, alpha(p.faint, op));
                }
            }
            y += e.h();
        }
    }
}

// what came out of a row, 0 to 1
struct Sub {
    row: usize,
    p: Page,
    k: Sp,
    t: f32,
}

pub struct Menu {
    pub surf: Surf,
    s: f32,
    main: Page,
    sub: Option<Sub>,
    // the one before it, on its way back in
    old: Option<Sub>,
    // the keyboard is in the second sheet
    inner: bool,
    wait: f32,
    org: (f32, f32),
    // the second sheet comes out to the left
    left: bool,
    up: bool,
    open: Sp,
    t: f32,
    back: Option<Back>,
    ink: Ink,
    mouse: (f32, f32),
    seen: bool,
    pub closing: bool,
}

impl Menu {
    pub fn new(cx: &Cx, es: Vec<Entry>, at: POINT) -> Result<Self> {
        let s = crate::dock::dpi(at.x as f32, at.y as f32);
        let a = crate::dock::work(at.x as f32, at.y as f32);
        let es: Vec<Entry> = es.into_iter().skip_while(|e| e.sep).collect();
        let main = Page::new(&cx.g, es);
        let subs: Vec<(usize, Page)> = main.es.iter().enumerate().filter(|e| !e.1.kids.is_empty()).map(|(i, e)| (i, Page::new(&cx.g, e.kids.clone()))).collect();
        let sw = subs.iter().map(|q| q.1.w).fold(0.0, f32::max);
        let (al, ar, at_, ab) = (a.left as f32 / s, a.right as f32 / s, a.top as f32 / s, a.bottom as f32 / s);
        let (px, py) = (at.x as f32 / s, at.y as f32 / s);
        // where the menu goes, then where there's room for what comes out of it
        let x = if px + main.w > ar { px - main.w } else { px }.max(al);
        let up = py + main.h > ab;
        let y = if up { (py - main.h).max(at_) } else { py };
        let left = sw > 0.0 && x + main.w + sw + 4.0 > ar;
        let low = subs.iter().map(|(i, q)| y + main.top(*i) + q.h).fold(y + main.h, f32::max).min(ab.max(y + main.h));
        let x0 = if left { x - sw } else { x } - SHADOW;
        let (w, h) = (main.w + sw + 2.0 * SHADOW, low - y + 2.0 * SHADOW);
        let (wx, wy, ww, wh) = ((x0 * s).round() as i32, ((y - SHADOW) * s).round() as i32, (w * s).ceil() as i32, (h * s).ceil() as i32);
        // what's under it, taken before it's there
        let back = desk::shot(&cx.g, wx, wy, ww, wh).ok();
        let hwnd = crate::window(crate::MENU, WS_POPUP, WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, wx, wy, ww, wh, None)?;
        let surf = cx.g.surf(hwnd, ww as u32, wh as u32, false)?;
        crate::show(hwnd, true);
        Ok(Self {
            surf,
            s,
            org: (x - x0, SHADOW),
            main,
            sub: None,
            old: None,
            inner: false,
            wait: 0.0,
            left,
            up,
            open: Sp { x: 0.0, v: 0.0, to: 1.0 },
            t: 0.0,
            back,
            ink: Ink::default(),
            mouse: (-1.0, -1.0),
            seen: false,
            closing: false,
        })
    }

    fn rect(&self) -> R {
        r(self.org.0, self.org.1, self.main.w, self.main.h)
    }
    fn side(&self, q: &Sub) -> R {
        let a = self.rect();
        let most = self.surf.ht as f32 / self.s - SHADOW - q.p.h;
        let y = (a.y + self.main.top(q.row)).min(most).max(SHADOW);
        r(if self.left { a.x - q.p.w + 3.0 } else { a.right() - 3.0 }, y, q.p.w, q.p.h)
    }

    pub fn close(&mut self) {
        self.closing = true;
        self.open.to = 0.0;
    }

    fn pull(&mut self, g: &Gfx, row: Option<usize>) {
        if self.sub.as_ref().map(|q| q.row) == row {
            return;
        }
        if let Some(mut q) = self.sub.take() {
            q.k.to = 0.0;
            self.old = Some(q);
        }
        self.inner = false;
        if let Some(i) = row {
            let k = match self.old.take_if(|o| o.row == i) {
                Some(o) => Sp { to: 1.0, ..o.k },
                _ => Sp { x: 0.0, v: 0.0, to: 1.0 },
            };
            self.sub = Some(Sub { row: i, p: Page::new(g, self.main.es[i].kids.clone()), k, t: 0.0 });
        }
    }

    fn pick(&mut self, cx: &mut Cx, inner: bool, i: usize) {
        let row = self.sub.as_ref().map(|q| q.row);
        let es = match &mut self.sub {
            Some(q) if inner => &mut q.p.es,
            _ => &mut self.main.es,
        };
        let e = es[i].clone();
        if e.sep {
            return;
        }
        if !e.kids.is_empty() {
            return self.pull(&cx.g, Some(i));
        }
        cx.out.push(e.cmd);
        if e.flip || e.one {
            for (j, x) in es.iter_mut().enumerate() {
                x.tick = if j == i { e.one || !e.tick } else { x.tick && !(e.one && x.one) };
            }
            // and it's still so when this sheet comes out again
            if let (true, Some(q), Some(j)) = (inner, &self.sub, row) {
                self.main.es[j].kids = q.p.es.clone();
            }
        } else {
            self.close();
        }
    }

    fn find(&mut self, g: &Gfx) {
        let (mx, my) = self.mouse;
        let side = self.sub.as_ref().map(|q| self.side(q));
        if let (Some(q), Some(b)) = (&mut self.sub, side) {
            if b.has(mx, my) {
                q.p.hov = q.p.at(b, mx, my);
                self.main.hov = None;
                self.inner = true;
                self.wait = 0.0;
                return;
            }
            q.p.hov = None;
        }
        self.inner = false;
        let was = self.main.hov;
        self.main.hov = self.main.at(self.rect(), mx, my);
        let Some(i) = self.main.hov else { return };
        if self.sub.as_ref().is_some_and(|q| q.row == i) {
            self.wait = 0.0;
        } else if was != self.main.hov || self.wait == 0.0 {
            // on the way over to an open sheet the mouse crosses other rows
            self.wait = if self.sub.is_some() {
                0.2
            } else if self.main.es[i].kids.is_empty() {
                0.0
            } else {
                0.06
            };
            if self.wait == 0.0 {
                self.pull(g, None);
            }
        }
    }

    pub fn event(&mut self, cx: &mut Cx, m: u32, w: usize, l: isize) {
        if self.closing {
            return;
        }
        match m {
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
                let at = ((l & 0xffff) as i16 as f32 / self.s, (l >> 16 & 0xffff) as i16 as f32 / self.s);
                // it opens under a mouse that isn't moving
                if m == WM_MOUSEMOVE && at == self.mouse {
                    return;
                }
                self.mouse = at;
                self.find(&cx.g);
                let on = self.rect().has(at.0, at.1) || self.sub.as_ref().is_some_and(|q| self.side(q).has(at.0, at.1));
                if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) {
                    self.seen = true;
                    if !on {
                        self.close();
                    }
                }
                // the button that opened the menu can still come up over it
                if m == WM_LBUTTONUP || m == WM_RBUTTONUP && self.seen {
                    let hov = if self.inner { self.sub.as_ref().and_then(|q| q.p.hov) } else { self.main.hov };
                    if let Some(i) = hov.filter(|_| on) {
                        self.pick(cx, self.inner, i);
                    }
                }
            }
            WM_ACTIVATE if w & 0xffff == 0 => self.close(),
            WM_CLOSE => self.close(),
            WM_KEYDOWN => {
                let inner = self.inner;
                let p = match &mut self.sub {
                    Some(q) if inner => &mut q.p,
                    _ => &mut self.main,
                };
                let n = p.es.len();
                match w {
                    0x28 => p.hov = p.next(1),
                    0x26 => p.hov = p.next(n - 1),
                    0x0d | 0x20 | 0x27 => {
                        if let Some(i) = p.hov {
                            if !p.es[i].kids.is_empty() {
                                self.pull(&cx.g, Some(i));
                                if let Some(q) = &mut self.sub {
                                    q.p.hov = Some(0);
                                }
                                self.inner = true;
                            } else if w != 0x27 {
                                self.pick(cx, inner, i);
                            }
                        }
                    }
                    0x25 if inner => self.pull(&cx.g, None),
                    0x1b if inner => self.pull(&cx.g, None),
                    0x1b => self.close(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub fn frame(&mut self, cx: &Cx, dt: f32) -> bool {
        self.t += dt;
        let mut mv = self.open.step(dt, if self.closing { 36.0 } else { 26.0 });
        if self.wait > 0.0 {
            self.wait -= dt;
            mv = true;
            if self.wait <= 0.0 {
                self.wait = 0.0;
                let to = self.main.hov.filter(|i| !self.main.es[*i].kids.is_empty());
                self.pull(&cx.g, to);
            }
        }
        mv |= self.main.step(dt) | (self.t < 0.45);
        if let Some(q) = &mut self.sub {
            q.t += dt;
            mv |= q.k.step(dt, 26.0) | q.p.step(dt) | (q.t < 0.45);
        }
        if let Some(q) = &mut self.old {
            mv = true;
            if !q.k.step(dt, 34.0) {
                self.old = None;
            }
        }

        let g = cx.g.clone();
        if self.surf.begin(&g, self.s).is_err() {
            return mv;
        }
        let c = &cx.cfg.calm();
        let o = self.open.x.clamp(0.0, 1.0);
        // readable over anything
        let min = match c.mode {
            _ if !c.plain => 0.0,
            crate::cfg::GLASS => 0.62,
            _ => 0.7,
        };
        let mut k = c.dressed();
        k.blur = k.blur.max(16.0);
        // like in the docks, unless it's over something else that's much lighter or darker
        let (here, wall) = (self.back.as_ref().map(|b| b.lum), cx.wall.as_ref().map(|b| b.lum));
        let lum = match (here, wall) {
            (Some(h), Some(w)) if (h - w).abs() < 0.25 => w,
            _ => here.or(wall).unwrap_or(0.2),
        };
        let (p, m) = self.ink.pal(c, lum, min, dt);
        mv |= m;
        let rad = c.radius.min(14.0);
        let ir = (rad - PAD + 1.0).max(5.0);
        let back = self.back.as_ref().map(|b| (b, 0.0, 0.0));
        let a = self.rect();
        for q in [&self.old, &self.sub].into_iter().flatten() {
            let t = q.k.x.clamp(0.0, 1.0);
            let b = self.side(q);
            // it grows out of the side of the menu
            let w = b.w * (0.35 + 0.65 * t);
            let b1 = r(if self.left { b.right() - w } else { b.x }, b.y, w, b.h * (0.7 + 0.3 * t));
            g.glass(&self.surf, b1, rad, c.mode, &k, min, back, t * o, 0.4);
            self.surf.pen(&g, || {
                g.clip(b1.grow(-1.0));
                let dx = (1.0 - t) * if self.left { 18.0 } else { -18.0 };
                q.p.draw(&g, &p, R { x: b.x + dx, ..b }, ir, 9.0, t * o, None);
                g.unclip();
            });
        }
        let h = a.h * (0.6 + 0.4 * o);
        let a1 = r(a.x, if self.up { a.bottom() - h } else { a.y }, a.w, h);
        g.glass(&self.surf, a1, rad, c.mode, &k, min, back, o, 0.4);
        self.surf.pen(&g, || {
            g.clip(a1.grow(-1.0));
            self.main.draw(&g, &p, a, ir, self.t, o, self.sub.as_ref().map(|q| q.row));
            g.unclip();
        });
        self.surf.show();
        mv
    }

    pub fn over(&self) -> bool {
        self.closing && self.open.rest()
    }
}
