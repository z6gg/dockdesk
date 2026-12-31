// what the settings, the task manager and the dock share: colours, the text field with its smooth caret, and widgets
use crate::anim::*;
use crate::cfg::*;
use crate::gfx::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

#[derive(Clone, Copy)]
pub struct Pal {
    pub text: C,
    pub sub: C,
    pub faint: C,
    pub line: C,
    pub hover: C,
    pub sel: C,
    // the secondary colour, or a plain one when there is none
    pub acc: C,
    pub on_acc: C,
    pub field: C,
    pub red: C,
}

// how light the background ends up
pub fn shine(c: &Cfg, behind: f32, min: f32) -> f32 {
    let k = c.look();
    mix((behind * k.bright).min(1.0), lum(k.color), k.opacity.max(min))
}

// text goes dark over something light and the other way around, gliding between the two
#[derive(Default)]
pub struct Ink {
    k: Sp,
    on: bool,
}

impl Ink {
    pub fn pal(&mut self, c: &Cfg, behind: f32, min: f32, dt: f32) -> (Pal, bool) {
        let l = shine(c, behind, min);
        // not back and forth around the middle
        self.k.to = (l > if self.k.to > 0.5 { 0.47 } else { 0.53 }) as u8 as f32;
        if !self.on {
            self.on = true;
            self.k.set(self.k.to);
        }
        let mv = self.k.step(dt, 16.0);
        let k = self.k.x.clamp(0.0, 1.0);
        let p = match k {
            0.0 => one(c, l, false),
            1.0 => one(c, l, true),
            _ => {
                let (a, b) = (one(c, l, false), one(c, l, true));
                let m = |a: C, b: C| [0, 1, 2, 3].map(|i| mix(a[i], b[i], k));
                Pal {
                    text: m(a.text, b.text),
                    sub: m(a.sub, b.sub),
                    faint: m(a.faint, b.faint),
                    line: m(a.line, b.line),
                    hover: m(a.hover, b.hover),
                    sel: m(a.sel, b.sel),
                    acc: m(a.acc, b.acc),
                    on_acc: m(a.on_acc, b.on_acc),
                    field: m(a.field, b.field),
                    red: m(a.red, b.red),
                }
            }
        };
        (p, mv)
    }
}

// each text on its own, for a dock that's over something light and something dark at once
#[derive(Default)]
pub struct Tones {
    all: RefCell<HashMap<u64, Sp>>,
    // what the whole dock has
    main: Cell<f32>,
    dt: Cell<f32>,
    moving: Cell<bool>,
}

impl Tones {
    pub fn start(&self, ink: &Ink, dt: f32) {
        self.main.set(ink.k.to);
        self.dt.set(dt);
        self.moving.set(false);
    }
    pub fn moving(&self) -> bool {
        self.moving.get()
    }
    // how dark the text is, 0 to 1, over something this light
    pub fn at(&self, key: u64, l: f32) -> f32 {
        let mut all = self.all.borrow_mut();
        let new = !all.contains_key(&key);
        let k = all.entry(key).or_default();
        // like the others unless that's hard to read, so it doesn't get patchy; and not back and forth
        let edge = if self.main.get() > 0.5 { 0.42 } else { 0.58 };
        let edge = if new { edge } else { edge + if k.to > 0.5 { -0.03 } else { 0.03 } };
        k.to = (l > edge) as u8 as f32;
        if new {
            k.set(k.to);
        }
        if k.step(self.dt.get(), 14.0) {
            self.moving.set(true);
        }
        k.x.clamp(0.0, 1.0)
    }
}

// a text's color, that much darker, as strong as it was
pub fn tone(k: f32, c: C) -> C {
    let (a, b) = (hex(LIGHT, 1.0), hex(DARK, 1.0));
    [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k), c[3]]
}

const LIGHT: u32 = 0xf6f6f8;
const DARK: u32 = 0x16161a;

fn one(c: &Cfg, l: f32, light: bool) -> Pal {
    let (ink, n) = if light { (DARK, 0.0) } else { (LIGHT, 1.0) };
    let v = |a: f32| [n, n, n, a];
    let ac = if c.acc_win { crate::desk::accent() } else { c.acc };
    let (acc, on_acc) = if c.acc_on {
        // one that would drown in the background gets lighter or darker until it doesn't
        let mut a = hex(ac, 1.0);
        let lu = |a: &[f32; 4]| a[0] * 0.3 + a[1] * 0.59 + a[2] * 0.11;
        for _ in 0..24 {
            if (lu(&a) - l).abs() > 0.34 && (lu(&a) > l) != light {
                break;
            }
            for v in &mut a[..3] {
                *v = if light { *v * 0.9 } else { (*v * 1.1 + 0.02).min(1.0) };
            }
        }
        (a, if lu(&a) > 0.6 { hex(0x111114, 1.0) } else { hex(0xffffff, 1.0) })
    } else {
        (hex(ink, 0.92), if light { hex(0xffffff, 1.0) } else { hex(0x141417, 1.0) })
    };
    let clear = c.look().clear;
    let k = |a: f32, b: f32| if clear { b } else { a };
    Pal {
        text: hex(ink, 1.0),
        sub: hex(ink, k(0.66, 0.82)),
        faint: hex(ink, k(0.42, 0.62)),
        line: v(k(0.09, 0.13)),
        hover: v(k(0.08, 0.1)),
        sel: if c.acc_on { alpha(acc, 0.28) } else { v(k(0.14, 0.17)) },
        acc,
        on_acc,
        field: v(k(0.07, 0.1)),
        red: if light { hex(0xc42b1c, 1.0) } else { hex(0xff6b61, 1.0) },
    }
}

// --- text field

struct Ch {
    c: char,
    x: f32,
    a: Sp,
}

pub struct Edit {
    t: Vec<Ch>,
    gone: Vec<Ch>,
    at: usize,
    from: usize,
    caret: Sp,
    lo: Sp,
    hi: Sp,
    org: Sp,
    blink: f32,
    size: f32,
    wt: u16,
    fresh: bool,
    drag: bool,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Did {
    No,
    Moved,
    Typed,
    Done,
    Cancel,
}

pub fn held(vk: u16) -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) < 0 }
}

impl Edit {
    pub fn new(t: &str, size: f32, wt: u16, all: bool) -> Self {
        let t: Vec<Ch> = t.chars().map(|c| Ch { c, x: 0.0, a: Sp::at(1.0) }).collect();
        let n = t.len();
        Self {
            t,
            gone: vec![],
            at: n,
            from: if all { 0 } else { n },
            caret: Sp::default(),
            lo: Sp::default(),
            hi: Sp::default(),
            org: Sp::default(),
            blink: 0.0,
            size,
            wt,
            fresh: true,
            drag: false,
        }
    }
    pub fn text(&self) -> String {
        self.t.iter().map(|c| c.c).collect()
    }
    fn span(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }
    fn cut(&mut self) {
        let (a, b) = self.span();
        for mut c in self.t.drain(a..b) {
            c.a.to = 0.0;
            self.gone.push(c);
        }
        (self.at, self.from) = (a, a);
    }
    pub fn put(&mut self, s: &str) {
        self.cut();
        for c in s.chars().filter(|c| !c.is_control()) {
            if self.t.len() >= 120 {
                break;
            }
            self.t.insert(self.at, Ch { c, x: 0.0, a: Sp { x: 0.0, v: 0.0, to: 1.0 } });
            self.at += 1;
        }
        self.from = self.at;
    }
    pub fn key(&mut self, vk: u32) -> Did {
        let (ctrl, shift) = (held(0x11), held(0x10));
        self.blink = 0.0;
        let word = |s: &Self, mut i: usize, d: isize| {
            let sp = |i: usize| s.t[i].c.is_whitespace();
            if d < 0 {
                while i > 0 && sp(i - 1) {
                    i -= 1
                }
                while i > 0 && !sp(i - 1) {
                    i -= 1
                }
            } else {
                while i < s.t.len() && !sp(i) {
                    i += 1
                }
                while i < s.t.len() && sp(i) {
                    i += 1
                }
            }
            i
        };
        let (a, b) = self.span();
        let to = match vk {
            0x0d => return Did::Done,
            0x1b => return Did::Cancel,
            0x25 if a != b && !shift => a,
            0x27 if a != b && !shift => b,
            0x25 if ctrl => word(self, self.at, -1),
            0x27 if ctrl => word(self, self.at, 1),
            0x25 => self.at.saturating_sub(1),
            0x27 => (self.at + 1).min(self.t.len()),
            0x24 => 0,
            0x23 => self.t.len(),
            0x08 | 0x2e => {
                if a == b {
                    self.from = match (vk, ctrl) {
                        (0x08, true) => word(self, self.at, -1),
                        (0x08, _) => self.at.saturating_sub(1),
                        (_, true) => word(self, self.at, 1),
                        _ => (self.at + 1).min(self.t.len()),
                    };
                }
                self.cut();
                return Did::Typed;
            }
            0x41 if ctrl => {
                (self.from, self.at) = (0, self.t.len());
                return Did::Moved;
            }
            0x43 | 0x58 if ctrl => {
                if a != b {
                    crate::desk::copy(&self.t[a..b].iter().map(|c| c.c).collect::<String>());
                    if vk == 0x58 {
                        self.cut();
                        return Did::Typed;
                    }
                }
                return Did::Moved;
            }
            0x56 if ctrl => {
                self.put(&crate::desk::pasted());
                return Did::Typed;
            }
            _ => return Did::No,
        };
        self.at = to;
        if !shift {
            self.from = to;
        }
        Did::Moved
    }
    pub fn char(&mut self, c: char) -> Did {
        if c.is_control() {
            return Did::No;
        }
        self.blink = 0.0;
        self.put(&c.to_string());
        Did::Typed
    }
    fn near(&self, x: f32, g: &Gfx) -> usize {
        let s = g.stops(&self.text(), self.size, self.wt);
        (0..s.len()).min_by(|a, b| (s[*a] - x).abs().total_cmp(&(s[*b] - x).abs())).unwrap_or(0)
    }
    // x is where the mouse is, in the same space as the box given to draw
    pub fn press(&mut self, x: f32, g: &Gfx) {
        self.at = self.near(x - self.org.x, g);
        if !held(0x10) {
            self.from = self.at;
        }
        self.drag = true;
        self.blink = 0.0;
    }
    pub fn pull(&mut self, x: f32, g: &Gfx) -> bool {
        if self.drag {
            self.at = self.near(x - self.org.x, g);
        }
        self.drag
    }
    pub fn lift(&mut self) {
        self.drag = false;
    }
    pub fn all(&mut self) {
        (self.from, self.at) = (0, self.t.len());
        self.drag = false;
    }
    pub fn draw(&mut self, g: &Gfx, a: R, al: Al, p: &Pal, dt: f32) {
        let s = self.text();
        let stops = g.stops(&s, self.size, self.wt);
        let w = *stops.last().unwrap();
        let cx = stops[self.at.min(stops.len() - 1)];
        // centred text stays centred, long text follows the caret
        self.org.to = if w + 2.0 < a.w && al == Al::M { a.x + (a.w - w) / 2.0 } else { a.x + (a.w - 2.0 - cx).min(0.0).max(a.w - 2.0 - w - 1.0).min(0.0) };
        let (lo, hi) = self.span();
        self.caret.to = cx;
        self.lo.to = stops[lo];
        self.hi.to = stops[hi];
        for (c, x) in self.t.iter_mut().zip(&stops) {
            c.x = *x;
        }
        if self.fresh {
            for s in [&mut self.caret, &mut self.lo, &mut self.hi, &mut self.org] {
                s.set(s.to);
            }
            self.fresh = false;
        }
        for s in [&mut self.caret, &mut self.lo, &mut self.hi] {
            s.step(dt, 60.0);
        }
        self.org.step(dt, 60.0);
        for c in self.t.iter_mut().chain(self.gone.iter_mut()) {
            c.a.step(dt, 130.0);
        }
        self.gone.retain(|c| c.a.x > 0.02);
        self.blink += dt;

        let o = self.org.x;
        g.clip(R { x: a.x - 2.0, w: a.w + 4.0, ..a });
        let lh = self.size * 1.4;
        let y = a.y + (a.h - lh) / 2.0;
        if self.hi.x - self.lo.x > 0.3 {
            g.fill(r(o + self.lo.x, y, self.hi.x - self.lo.x, lh), 3.0, alpha(p.acc, 0.3));
        }
        // joined scripts (Arabic and the like) can't be drawn letter by letter
        if s.chars().any(|c| c >= '\u{590}') {
            g.text(&s, r(o, a.y, w + 40.0, a.h), self.size, self.wt, p.text, Al::L);
        } else {
            for c in self.t.iter().chain(self.gone.iter()) {
                let k = c.a.x;
                g.text(c.c.encode_utf8(&mut [0; 4]), r(o + c.x, a.y, 60.0, a.h), self.size, self.wt, alpha(p.text, k), Al::L);
            }
        }
        // a soft blink: on for a while, then it breathes
        let b = if self.blink < 0.35 { 1.0 } else { 0.5 + 0.5 * ((self.blink - 0.35) * 8.4).cos() };
        g.fill(r(o + self.caret.x - 0.75, y + 1.0, 1.6, lh - 2.0), 1.0, alpha(p.acc, b));
        g.unclip();
    }
}

// --- widgets: drawn and handled in one go, their state is found by name

#[derive(Default)]
pub struct Ui {
    pub mx: f32,
    pub my: f32,
    pub down: bool,
    pub hit: bool,
    pub rel: bool,
    pub dbl: bool,
    pub right: bool,
    pub wheel: f32,
    pub keys: Vec<u32>,
    pub chars: Vec<char>,
    // shortcuts pressed while one is asked for: what's held, and the key
    pub combos: Vec<(u32, u32)>,
    pub dt: f32,
    pub moving: bool,
    pub hand: bool,
    pub ibeam: bool,
    pub act: u64,
    pub focus: u64,
    pub edit: Option<Edit>,
    // nothing outside of this reacts to the mouse
    pub area: Option<R>,
    pub vals: HashMap<u64, Sp>,
    pub wheel_pic: Option<ID2D1Bitmap1>,
}

pub fn id(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

impl Ui {
    pub fn over(&self, a: R) -> bool {
        a.has(self.mx, self.my) && self.area.map_or(true, |z| z.has(self.mx, self.my))
    }
    // the first time a value is asked for it starts at its goal
    pub fn ease(&mut self, key: u64, to: f32, w: f32) -> f32 {
        let dt = self.dt;
        let s = self.vals.entry(key).or_insert(Sp::at(to));
        s.to = to;
        self.moving |= s.step(dt, w);
        s.x
    }
    pub fn from(&mut self, key: u64, from: f32, to: f32, w: f32) -> f32 {
        self.vals.entry(key).or_insert(Sp { x: from, v: 0.0, to });
        self.ease(key, to, w)
    }
    pub fn jump(&mut self, key: u64, x: f32) {
        self.vals.insert(key, Sp::at(x));
    }
    pub fn click(&mut self, key: u64, a: R) -> bool {
        let o = self.over(a);
        self.hand |= o;
        if o && self.hit {
            self.act = key;
        }
        o && self.rel && self.act == key
    }
    pub fn done(&mut self) {
        if self.rel {
            self.act = 0;
        }
        (self.hit, self.rel, self.dbl, self.right, self.wheel) = (false, false, false, false, 0.0);
        self.keys.clear();
        self.combos.clear();
        self.chars.clear();
    }

    pub fn toggle(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, on: &mut bool, can: bool) -> bool {
        let c = can && self.click(key, a);
        if c {
            *on = !*on;
        }
        let t = self.ease(key, *on as u8 as f32, 24.0);
        let press = self.act == key;
        let q = self.ease(key ^ 1, press as u8 as f32, 30.0);
        let s = r(a.right() - 40.0, a.y + (a.h - 22.0) / 2.0, 40.0, 22.0);
        let e = self.ease(key ^ 2, if can { 1.0 } else { 0.35 }, 24.0);
        g.fill(s, 11.0, alpha(p.sel, (1.0 - t) * e));
        g.fill(s, 11.0, alpha(p.acc, t * e));
        let w = 14.0 + q * 4.0;
        let x = mix(s.x + 4.0, s.right() - 4.0 - w, t);
        let k = [0, 1, 2, 3].map(|i| mix(p.text[i], p.on_acc[i], t));
        g.fill(r(x, s.y + 4.0, w, 14.0), 7.0, alpha(k, e));
        c
    }

    pub fn slider(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, v: &mut f32, lo: f32, hi: f32, def: f32, step: f32) -> bool {
        let o = self.over(a.grow(4.0));
        self.hand |= o;
        let was = *v;
        if o && self.hit {
            self.act = key;
        }
        if o && self.dbl {
            *v = def;
            self.act = 0;
        }
        if self.act == key {
            let t = ((self.mx - a.x - 8.0) / (a.w - 16.0)).clamp(0.0, 1.0);
            *v = (mix(lo, hi, t) / step).round() * step;
        }
        let t = self.ease(key, (*v - lo) / (hi - lo), 32.0).clamp(0.0, 1.0);
        let q = self.ease(key ^ 1, (o || self.act == key) as u8 as f32, 26.0);
        let y = a.y + a.h / 2.0;
        g.fill(r(a.x, y - 2.0, a.w, 4.0), 2.0, p.sel);
        let x = a.x + 8.0 + (a.w - 16.0) * t;
        g.fill(r(a.x, y - 2.0, x - a.x, 4.0), 2.0, p.acc);
        let k = 7.0 + q * 1.5;
        g.fill(r(x - k, y - k, 2.0 * k, 2.0 * k), k, p.acc);
        g.fill(r(x - k + 3.0, y - k + 3.0, 2.0 * k - 6.0, 2.0 * k - 6.0), k, p.on_acc);
        was != *v
    }

    pub fn pick(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, names: &[&str], v: &mut usize) -> bool {
        g.fill(a, 9.0, p.field);
        let w = (a.w - 6.0) / names.len() as f32;
        let x = self.ease(key, *v as f32, 24.0);
        g.fill(r(a.x + 3.0 + x * w, a.y + 3.0, w, a.h - 6.0), 7.0, p.acc);
        let mut ch = false;
        for (i, n) in names.iter().enumerate() {
            let c = r(a.x + 3.0 + i as f32 * w, a.y + 3.0, w, a.h - 6.0);
            if self.click(key + 2 + i as u64, c) && *v != i {
                *v = i;
                ch = true;
            }
            let t = 1.0 - (x - i as f32).abs().min(1.0);
            let k = [0, 1, 2, 3].map(|j| mix(p.sub[j], p.on_acc[j], t));
            g.text(n, c, 13.0, 600, k, Al::M);
        }
        ch
    }

    pub fn button(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, t: &str, on: bool) -> bool {
        let c = on && self.click(key, a);
        let h = self.ease(key, (on && self.over(a)) as u8 as f32, 26.0);
        let q = self.ease(key ^ 1, (self.act == key) as u8 as f32, 34.0);
        let e = self.ease(key ^ 2, on as u8 as f32, 22.0);
        let b = a.grow(-q);
        g.fill(b, 8.0, p.field);
        g.fill(b, 8.0, alpha(p.hover, h));
        g.text(t, b, 13.0, 600, alpha(p.text, 0.4 + 0.6 * e), Al::M);
        c
    }

    // the pages of a window, on its left; what was clicked
    pub fn nav(&mut self, g: &Gfx, p: &Pal, tint: bool, pages: &[(&str, &str)], page: usize, seek: bool, a: R, slim: f32) -> Option<usize> {
        let mut out = None;
        let at = self.ease(id("page"), page as f32, 24.0);
        let shown = self.ease(id("page on"), !seek as u8 as f32, 26.0);
        g.fill(r(a.x, a.y + at * 40.0, a.w, 36.0), 9.0, alpha(p.sel, shown));
        for (i, (n, ic)) in pages.iter().enumerate() {
            let b = r(a.x, a.y + i as f32 * 40.0, a.w, 36.0);
            let key = id("page") + 1 + i as u64;
            if self.click(key, b) && (page != i || seek) {
                out = Some(i);
            }
            let on = (1.0 - (at - i as f32).abs().min(1.0)) * shown;
            let o = self.over(b) as u8 as f32;
            let o = self.ease(key, o, 30.0);
            // never both the highlight and the selection
            g.fill(b, 9.0, alpha(p.hover, o * (1.0 - on)));
            let ink = if tint { [0, 1, 2, 3].map(|j| mix(p.text[j], p.acc[j], on)) } else { p.text };
            g.glyph(ic, r(b.x + 2.0, b.y, 36.0, b.h), 15.0, alpha(ink, 0.65 + 0.35 * on));
            g.text(n, r(b.x + 40.0, b.y, (b.w - 44.0).max(0.0), b.h), 13.5, 500, alpha(p.text, (0.72 + 0.28 * on) * (1.0 - slim)), Al::L);
        }
        out
    }

    // the one that's meant to be pressed
    pub fn main_button(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, t: &str) -> bool {
        let c = self.click(key, a);
        let h = self.ease(key, self.over(a) as u8 as f32, 26.0);
        let q = self.ease(key ^ 1, (self.act == key) as u8 as f32, 34.0);
        let b = a.grow(-q);
        g.fill(b, 8.0, p.acc);
        g.fill(b, 8.0, alpha(p.on_acc, h * 0.12));
        g.text(t, b, 13.0, 600, p.on_acc, Al::M);
        c
    }

    // true whenever the text changed
    pub fn field(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, v: &mut String, hint: &str) -> bool {
        let o = self.over(a);
        self.ibeam |= o;
        let on = self.focus == key;
        let q = self.ease(key, on as u8 as f32, 24.0);
        g.fill(a, 8.0, p.field);
        g.stroke(a.grow(-0.5), 8.0, alpha(p.acc, q * 0.8), 1.2);
        let t = r(a.x + 10.0, a.y, a.w - 20.0, a.h);
        if o && self.hit && !on {
            self.focus = key;
            self.edit = Some(Edit::new(v, 13.5, 400, false));
        } else if on && self.hit && !o {
            self.focus = 0;
            self.edit = None;
        }
        let mut ch = false;
        if self.focus == key {
            if let Some(mut e) = self.edit.take() {
                let mut keep = true;
                if o && self.hit {
                    e.press(self.mx, g);
                }
                if o && self.dbl {
                    e.all();
                }
                if self.down {
                    e.pull(self.mx, g);
                }
                if self.rel {
                    e.lift();
                }
                for k in std::mem::take(&mut self.keys) {
                    match e.key(k) {
                        Did::Typed => ch = true,
                        Did::Done | Did::Cancel => keep = false,
                        _ => {}
                    }
                }
                for c in std::mem::take(&mut self.chars) {
                    ch |= e.char(c) == Did::Typed;
                }
                e.draw(g, t, Al::L, p, self.dt);
                self.moving = true;
                if ch {
                    *v = e.text();
                }
                if keep {
                    self.edit = Some(e);
                } else {
                    self.focus = 0;
                }
            }
        } else {
            g.text(v, t, 13.5, 400, p.text, Al::L);
        }
        if v.is_empty() {
            g.text(hint, t, 13.5, 400, p.faint, Al::L);
        }
        ch
    }

    // hue around, saturation outwards, brightness on the slider beside it
    pub fn wheel(&mut self, g: &Gfx, p: &Pal, key: u64, a: R, v: &mut u32) -> bool {
        let was = *v;
        let d = a.h;
        let (mut hu, mut sa, mut va) = hsv(*v);
        // grey has no hue and black no saturation: keep what the wheel shows
        if let (Some(h), true) = (self.vals.get(&(key ^ 4)), sa < 0.004 || va < 0.004) {
            hu = h.x;
        }
        if let (Some(s), true) = (self.vals.get(&(key ^ 5)), va < 0.004) {
            sa = s.x;
        }
        let c = r(a.x, a.y, d, d);
        let (cx, cy) = c.mid();
        let rad = d / 2.0;
        let (dx, dy) = (self.mx - cx, self.my - cy);
        if self.over(c) && dx.hypot(dy) <= rad {
            self.hand = true;
            if self.hit {
                self.act = key;
            }
        }
        if self.act == key {
            hu = (dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0);
            sa = (dx.hypot(dy) / (rad - 4.0)).min(1.0);
            if va < 0.05 {
                va = 0.5;
            }
        }
        if self.wheel_pic.is_none() {
            self.wheel_pic = disc(g);
        }
        if let Some(b) = &self.wheel_pic {
            g.bmp(b, c, 1.0);
        }
        self.jump(key ^ 4, hu);
        self.jump(key ^ 5, sa);
        let full = unhsv(hu, sa, 1.0);
        let ang = hu * std::f32::consts::TAU;
        let (kx, ky) = (cx + ang.cos() * sa * (rad - 4.0), cy + ang.sin() * sa * (rad - 4.0));
        let q = self.ease(key ^ 6, (self.act == key) as u8 as f32, 30.0);
        let k = 7.0 + q * 2.0;
        g.fill(r(kx - k, ky - k, 2.0 * k, 2.0 * k), k, [1.0; 4]);
        g.fill(r(kx - k + 2.0, ky - k + 2.0, 2.0 * k - 4.0, 2.0 * k - 4.0), k, hex(full, 1.0));

        let x = a.x + d + 22.0;
        let w = a.right() - x;
        g.text("Brightness", r(x, a.y, w, 18.0), 12.0, 400, p.sub, Al::L);
        let def = va;
        self.slider(g, p, key ^ 8, r(x, a.y + 20.0, w, 22.0), &mut va, 0.0, 1.0, def, 0.005);
        let mut n = unhsv(hu, sa, va);
        if self.act != key && self.act != key ^ 8 {
            n = was;
        }
        let mut h = format!("{n:06X}");
        if self.focus == key ^ 16 {
            h = self.edit.as_ref().map_or(h, |e| e.text());
        }
        g.fill(r(x, a.y + 52.0, 30.0, 30.0), 8.0, hex(n, 1.0));
        g.stroke(r(x, a.y + 52.0, 30.0, 30.0).grow(-0.5), 8.0, p.line, 1.0);
        if self.field(g, p, key ^ 16, r(x + 38.0, a.y + 52.0, (w - 38.0).min(110.0), 30.0), &mut h, "RRGGBB") {
            let t = h.trim().trim_start_matches('#');
            if let (6, Ok(c)) = (t.len(), u32::from_str_radix(t, 16)) {
                n = c;
            }
        }
        let set = [0x1b1b1f, 0x000000, 0xffffff, 0x1f2a44, 0x3b1f44, 0x173a34, 0x4c8dff, 0xff7a59];
        let sw = 20.0;
        for (i, c) in set.iter().enumerate() {
            let b = r(x + i as f32 * (sw + 7.0), a.y + 96.0, sw, sw);
            if b.right() > a.right() + 1.0 {
                break;
            }
            if self.click(key + 40 + i as u64, b) {
                n = *c;
            }
            let o = self.over(b);
            let t = self.ease(key + 40 + i as u64, o as u8 as f32, 28.0);
            g.fill(b.grow(t * 1.5), 11.0, hex(*c, 1.0));
            g.stroke(b.grow(t * 1.5 - 0.5), 11.0, p.faint, 1.0);
        }
        *v = n;
        was != n
    }
}

pub fn hsv(c: u32) -> (f32, f32, f32) {
    let [r, g, b, _] = hex(c, 1.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d == 0.0 {
        0.0
    } else if hi == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if hi == 0.0 { 0.0 } else { d / hi }, hi)
}

pub fn unhsv(h: f32, s: f32, v: f32) -> u32 {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    f(5.0) << 16 | f(3.0) << 8 | f(1.0)
}

fn disc(g: &Gfx) -> Option<ID2D1Bitmap1> {
    let n = 320i32;
    let rad = n as f32 / 2.0;
    let mut px = vec![0u8; (n * n * 4) as usize];
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - rad, y as f32 + 0.5 - rad);
            let d = dx.hypot(dy);
            let a = (rad - d).clamp(0.0, 1.0);
            let c = hex(unhsv((dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0), (d / rad).min(1.0), 1.0), 1.0);
            let i = ((y * n + x) * 4) as usize;
            for (j, k) in [2, 1, 0].iter().enumerate() {
                px[i + j] = (c[*k] * a * 255.0) as u8;
            }
            px[i + 3] = (a * 255.0) as u8;
        }
    }
    g.bmp_from(n as u32, n as u32, &px)
}
