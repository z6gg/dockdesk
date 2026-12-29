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
    label: String,
    glyph: &'static str,
    cmd: Cmd,
    kids: Vec<Entry>,
    tick: bool,
    red: bool,
    sep: bool,
    back: bool,
}

impl Entry {
    pub fn new(label: &str, glyph: &'static str, cmd: Cmd) -> Self {
        Self { label: label.into(), glyph, cmd, kids: vec![], tick: false, red: false, sep: false, back: false }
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

struct Page {
    es: Vec<Entry>,
    w: f32,
    h: f32,
}

pub struct Menu {
    pub surf: Surf,
    s: f32,
    pages: Vec<Page>,
    old: Option<(Page, f32, Sp)>,
    hov: Option<usize>,
    hy: Sp,
    ha: Sp,
    w: Sp,
    h: Sp,
    open: Sp,
    t: f32,
    left: bool,
    up: bool,
    back: Option<Back>,
    mouse: (f32, f32),
    pub closing: bool,
}

fn page(g: &Gfx, es: Vec<Entry>) -> Page {
    let w = es.iter().map(|e| g.width(&e.label, 13.0, 400)).fold(0.0, f32::max) + 36.0 + 44.0;
    let h = es.iter().map(|e| e.h()).sum::<f32>() + 2.0 * PAD;
    Page { es, w: w.clamp(190.0, 360.0), h }
}

fn most(g: &Gfx, es: &[Entry]) -> (f32, f32) {
    let p = page(g, es.to_vec());
    es.iter().filter(|e| !e.kids.is_empty()).fold((p.w, p.h), |m, e| {
        let k = most(g, &e.kids);
        (m.0.max(k.0), m.1.max(k.1 + ROW))
    })
}

impl Menu {
    pub fn new(cx: &Cx, es: Vec<Entry>, at: POINT) -> Result<Self> {
        let s = crate::dock::dpi(at.x as f32, at.y as f32);
        let a = crate::dock::work(at.x as f32, at.y as f32);
        let es: Vec<Entry> = es.into_iter().skip_while(|e| e.sep).collect();
        let (mw, mh) = most(&cx.g, &es);
        let p = page(&cx.g, es);
        let (x, y) = (at.x as f32 / s, at.y as f32 / s);
        let left = x + mw > a.right as f32 / s;
        let up = y + p.h > a.bottom as f32 / s;
        let (w, h) = (((mw + 2.0 * SHADOW) * s) as i32, ((mh + 2.0 * SHADOW) * s) as i32);
        let px = at.x - if left { w - (SHADOW * s) as i32 } else { (SHADOW * s) as i32 };
        let py = at.y - if up { h - (SHADOW * s) as i32 } else { (SHADOW * s) as i32 };
        // what's under it, taken before it's there
        let solid = cx.cfg.mode == crate::cfg::SOLID && cx.cfg.look().opacity > 0.995;
        let back = if solid { None } else { desk::shot(&cx.g, px, py, w, h).ok() };
        let hwnd = crate::window(crate::MENU, WS_POPUP, WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_TOPMOST, px, py, w, h, None)?;
        let surf = cx.g.surf(hwnd, w as u32, h as u32, false)?;
        crate::show(hwnd, true);
        Ok(Self {
            surf,
            s,
            w: Sp::at(p.w),
            h: Sp { x: p.h * 0.55, v: 0.0, to: p.h },
            pages: vec![p],
            old: None,
            hov: None,
            hy: Sp::default(),
            ha: Sp::default(),
            open: Sp { x: 0.0, v: 0.0, to: 1.0 },
            t: 0.0,
            left,
            up,
            back,
            mouse: (-1.0, -1.0),
            closing: false,
        })
    }

    fn rect(&self) -> R {
        let (w, h) = (self.surf.w as f32 / self.s, self.surf.ht as f32 / self.s);
        let x = if self.left { w - SHADOW - self.w.x } else { SHADOW };
        let y = if self.up { h - SHADOW - self.h.x } else { SHADOW };
        r(x, y, self.w.x, self.h.x)
    }

    pub fn close(&mut self) {
        self.closing = true;
        self.open.to = 0.0;
    }

    fn turn(&mut self, to: Option<Page>) {
        let dir = if to.is_some() { 1.0 } else { -1.0 };
        let old = match to {
            Some(p) => {
                let o = self.pages.last().unwrap();
                let o = Page { es: o.es.clone(), w: o.w, h: o.h };
                self.pages.push(p);
                o
            }
            _ => self.pages.pop().unwrap(),
        };
        self.old = Some((old, dir, Sp { x: 0.0, v: 0.0, to: 1.0 }));
        let p = self.pages.last().unwrap();
        (self.w.to, self.h.to) = (p.w, p.h);
        self.hov = None;
        self.find();
    }

    fn pick(&mut self, cx: &mut Cx, i: usize) {
        let e = self.pages.last().unwrap().es[i].clone();
        if e.back {
            self.turn(None);
        } else if !e.kids.is_empty() {
            let mut es = vec![Entry { back: true, ..Entry::new(&e.label, "\u{E76B}", Cmd::Nothing) }];
            es.extend(e.kids);
            let p = page(&cx.g, es);
            self.turn(Some(p));
        } else if !e.sep {
            cx.out.push(e.cmd);
            self.close();
        }
    }

    fn find(&mut self) {
        let a = self.rect();
        let (mx, my) = self.mouse;
        let mut y = a.y + PAD;
        let mut hit = None;
        for (i, e) in self.pages.last().unwrap().es.iter().enumerate() {
            if !e.sep && r(a.x, y, a.w, e.h()).has(mx, my) {
                hit = Some(i);
            }
            y += e.h();
        }
        self.hov = hit;
    }

    pub fn event(&mut self, cx: &mut Cx, m: u32, w: usize, l: isize) {
        if self.closing {
            return;
        }
        match m {
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
                self.mouse = ((l & 0xffff) as i16 as f32 / self.s, (l >> 16 & 0xffff) as i16 as f32 / self.s);
                self.find();
                if matches!(m, WM_LBUTTONDOWN | WM_RBUTTONDOWN) && !self.rect().has(self.mouse.0, self.mouse.1) {
                    self.close();
                }
                // the button that opened the menu can still come up over it
                if let (WM_LBUTTONUP, Some(i)) = (m, self.hov) {
                    self.pick(cx, i);
                }
            }
            WM_ACTIVATE if w & 0xffff == 0 => self.close(),
            WM_KEYDOWN => {
                let es = &self.pages.last().unwrap().es;
                let n = es.len();
                let step = |from: Option<usize>, d: usize| {
                    let mut i = from.unwrap_or(if d == 1 { n - 1 } else { 0 });
                    for _ in 0..n {
                        i = (i + d) % n;
                        if !es[i].sep {
                            break;
                        }
                    }
                    Some(i)
                };
                match w {
                    0x28 => self.hov = step(self.hov, 1),
                    0x26 => self.hov = step(self.hov, n - 1),
                    0x0d | 0x27 => {
                        if let Some(i) = self.hov {
                            if w == 0x0d || !es[i].kids.is_empty() {
                                self.pick(cx, i);
                            }
                        }
                    }
                    0x25 if self.pages.len() > 1 => self.turn(None),
                    0x1b => self.close(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    pub fn frame(&mut self, cx: &Cx, dt: f32) -> bool {
        self.t += dt;
        let mut mv = self.open.step(dt, if self.closing { 30.0 } else { 20.0 }) | self.w.step(dt, 24.0) | self.h.step(dt, 22.0);
        if let Some(o) = &mut self.old {
            mv = true;
            if !o.2.step(dt, 17.0) {
                self.old = None;
            }
        }
        let es = &self.pages.last().unwrap().es;
        if let Some(i) = self.hov {
            self.hy.to = es[..i].iter().map(|e| e.h()).sum();
            if self.ha.x < 0.05 {
                self.hy.x = self.hy.to;
            }
        }
        self.ha.to = self.hov.is_some() as u8 as f32;
        mv |= self.hy.step(dt, 34.0) | self.ha.step(dt, 28.0);
        mv |= self.t < 0.5;

        let g = cx.g.clone();
        if self.surf.begin(&g, self.s).is_err() {
            return mv;
        }
        let c = &cx.cfg;
        let a = self.rect();
        let o = self.open.x.clamp(0.0, 1.0);
        // glass stays readable over anything
        let min = if c.mode == crate::cfg::GLASS { 0.5 } else { 0.35 };
        let mut k = c.look().clone();
        k.blur = k.blur.max(14.0);
        let lum = self.back.as_ref().map_or(0.2, |b| b.lum);
        let p = pal(c, lum, min);
        let rad = c.radius.min(14.0);
        g.glass(&self.surf, a, rad, c.mode, &k, min, self.back.as_ref().map(|b| (b, 0.0, 0.0)), o, 0.4);
        self.surf.pen(&g, || {
            g.clip(a.grow(-1.0));
            let ir = (rad - PAD + 1.0).max(5.0);
            let y0 = a.y + PAD;
            g.fill(r(a.x + PAD, y0 + self.hy.x, a.w - 2.0 * PAD, ROW), ir, alpha(p.hover, self.ha.x * 1.3 * o));
            let list = |es: &[Entry], w: f32, dx: f32, op: f32, enter: bool| {
                let mut y = y0;
                for (i, e) in es.iter().enumerate() {
                    // the rows come in one after the other
                    let k = if enter { ((self.t - 0.02 - i as f32 * 0.014) / 0.16).clamp(0.0, 1.0) } else { 1.0 };
                    let k = 1.0 - (1.0 - k) * (1.0 - k);
                    let (op, y1) = (op * k * o, y + (1.0 - k) * 7.0);
                    let x = a.x + dx;
                    if e.sep {
                        g.fill(r(x + PAD + 8.0, y1 + SEP / 2.0 - 0.5, w - 2.0 * PAD - 16.0, 1.0), 0.0, alpha(p.line, op));
                    } else {
                        let ink = if e.red { p.red } else { p.text };
                        g.glyph(e.glyph, r(x + PAD + 4.0, y1, 28.0, ROW), if e.back { 11.0 } else { 14.0 }, alpha(if e.red { p.red } else { p.sub }, op));
                        g.text(&e.label, r(x + 42.0, y1, w - 42.0 - 34.0, ROW), 13.0, if e.back { 600 } else { 400 }, alpha(ink, op), Al::L);
                        let end = r(x + w - PAD - 30.0, y1, 28.0, ROW);
                        if e.tick {
                            g.glyph("\u{E73E}", end, 12.0, alpha(if c.acc_on { p.acc } else { p.text }, op));
                        } else if !e.kids.is_empty() {
                            g.glyph("\u{E76C}", end, 10.0, alpha(p.faint, op));
                        }
                    }
                    y += e.h();
                }
            };
            let now = self.pages.last().unwrap();
            match &self.old {
                Some((q, dir, t)) => {
                    list(&q.es, q.w, -dir * t.x * 60.0, (1.0 - t.x * 1.7).max(0.0), false);
                    list(&now.es, now.w, dir * (1.0 - t.x) * 60.0, t.x, false);
                }
                _ => list(&now.es, now.w, 0.0, 1.0, true),
            }
            g.unclip();
        });
        self.surf.show();
        mv
    }

    pub fn over(&self) -> bool {
        self.closing && self.open.rest()
    }
}
