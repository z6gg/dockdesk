// the small window that says there's a newer version, and afterwards what's new in it.
// It's at the corner of the screen, or inside the settings while those are open
use crate::anim::*;
use crate::cfg::Cfg;
use crate::desk;
use crate::gfx::*;
use crate::ui::*;
use crate::update::{self, Line, St, Up};
use crate::win::{self, Win, BAR, LOGO};
use crate::{Cmd, Cx};
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows::Win32::UI::WindowsAndMessaging::*;

const W: f32 = 372.0;
const WIDE: f32 = 440.0;
const LINE: f32 = 24.0;
// how long the way back to the corner takes
const BACK: f32 = 0.55;

// a piece of text and where it goes: indent, y, size, weight, how bright, and with a dot before it
struct Bit(f32, f32, f32, u16, bool, bool, String);

// what's written on it
#[derive(Default)]
struct Sheet {
    // it's about the version that runs now, and what came after this one
    was: Option<String>,
    bits: Vec<Bit>,
    // how wide the lines were made
    wide: f32,
    tall: f32,
    scroll: f32,
    up: Up,
    out: Vec<Cmd>,
}

// on its way back it's a picture in a window that has room for the whole way. A window that moves
// is never in step with what's drawn in it, and only goes by whole pixels
struct Glide {
    surf: Surf,
    s: f32,
    pic: ID2D1Bitmap1,
    // where it starts and ends in there, in pixels
    from: (f32, f32),
    to: (f32, f32),
    size: (f32, f32),
    // where the window is on the wallpaper
    off: (f32, f32),
    // frames until the real one is under it for sure
    end: u8,
}

// off gently, and to a stop even more so
fn ease(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0).powf(0.75);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

fn still(h: windows::Win32::Foundation::HWND) {
    let on = 1i32;
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4);
    }
}

// frames until it goes: the settings are gone by then, and what that took doesn't show
const LEAVE: u8 = crate::STAY + 3;

// one more frame of the way back; one that took too long doesn't make it jump
fn way(wait: &mut u8, t: f32, from: f32, dt: f32) -> (f32, Sp) {
    if *wait > 0 {
        *wait -= 1;
        return (0.0, Sp::at(from));
    }
    let t = (t + dt.min(0.034) / BACK).min(1.0);
    (t, Sp::at(if t < 1.0 { from * (1.0 - ease(t)) } else { 0.0 }))
}

impl Glide {
    fn new(cx: &Cx, w: &Win, pic: ID2D1Bitmap1, from: (i32, i32), to: (i32, i32)) -> Result<Self> {
        let (s, at) = (w.s, w.at());
        let far = (SHADOW * s) as i32;
        let (x, y) = (from.0.min(to.0) - far, from.1.min(to.1) - far);
        let (wd, ht) = ((from.0 - to.0).abs() + at[2] + 2 * far, (from.1 - to.1).abs() + at[3] + 2 * far);
        let real = x + if crate::quiet() { crate::AWAY } else { 0 };
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST;
        let h = crate::window(crate::OUT, WS_POPUP, ex, real, y, wd, ht, None)?;
        still(h);
        let v = desk::screen();
        let d = |p: (i32, i32)| ((p.0 - x) as f32, (p.1 - y) as f32);
        Ok(Self {
            surf: cx.g.surf(h, wd as u32, ht as u32, false)?,
            s,
            pic,
            from: d(from),
            to: d(to),
            size: (at[2] as f32, at[3] as f32),
            off: ((real - v.left) as f32, (y - v.top) as f32),
            end: 0,
        })
    }
    // k: 1 in the settings, 0 at the corner
    fn draw(&mut self, g: &Gfx, c: &Cfg, wall: &Back, k: f32, shadow: bool) {
        if self.surf.begin(g, self.s).is_err() {
            return;
        }
        let (s, rad, back) = (self.s, c.bend(), Some((wall, self.off.0, self.off.1)));
        let a = r(mix(self.to.0, self.from.0, k) / s, mix(self.to.1, self.from.1, k) / s, self.size.0 / s, self.size.1 / s);
        g.even.set(3.0);
        g.glass(&self.surf, a, rad, c.mode, &c.dressed(), 0.0, back, 1.0, if shadow { 0.45 * k } else { 0.0 });
        // it begins as it was in there
        g.even.set(1.0);
        g.glass(&self.surf, a, rad, c.mode, c.look(), 1.0, None, k, 0.0);
        g.even.set(0.0);
        self.surf.pen(g, || g.part(&self.pic, r(0.0, 0.0, self.size.0, self.size.1), a, 1.0));
        self.surf.show();
    }
}

pub struct News {
    // only while it isn't in the settings
    win: Option<Win>,
    sheet: Sheet,
    size: (f32, f32),
    ui: Ui,
    ink: Ink,
    logo: (i32, Option<ID2D1Bitmap1>),
    // how much of it is there in the settings; when it didn't fly in it rises a bit
    card: Sp,
    rise: bool,
    // on its way from the corner, 0, to the settings, 1
    fly: Sp,
    // the way back: how much of the time is over, and from where
    t: f32,
    start: f32,
    glide: Option<Glide>,
    corner: (i32, i32),
    // the middle of its place in the settings, on the screen
    spot: (i32, i32),
    // frames until it leaves, the settings are still there under it
    wait: u8,
    over: bool,
}

fn wrap(g: &Gfx, t: &str, size: f32, wt: u16, w: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in t.split_whitespace() {
        let l = out.last_mut().unwrap();
        let next = if l.is_empty() { word.to_string() } else { format!("{l} {word}") };
        if !l.is_empty() && g.width(&next, size, wt) > w {
            out.push(word.into());
        } else {
            *l = next;
        }
    }
    out.retain(|l| !l.is_empty());
    out
}

impl Sheet {
    fn lay(&mut self, g: &Gfx, wide: f32) {
        let Some(was) = self.was.as_ref().filter(|_| (self.wide - wide).abs() > 0.5) else { return };
        let (mut y, mut bits) = (0.0, vec![]);
        let l = update::changes(was);
        let many = l.iter().filter(|l| matches!(l, Line::Ver(_))).count() > 1;
        for l in l {
            match l {
                Line::Ver(v) if many => {
                    bits.push(Bit(0.0, y + 6.0, 15.0, 600, true, false, format!("Version {v}")));
                    y += 34.0;
                }
                Line::Ver(_) => {}
                Line::Part(t) => {
                    bits.push(Bit(0.0, y + 4.0, 12.5, 600, false, false, t));
                    y += 28.0;
                }
                Line::Item(a, b) => {
                    let mut dot = true;
                    for (t, size, wt) in [(a, 13.5, 600), (b, 13.0, 400)] {
                        for s in wrap(g, &t, size, wt, wide - 40.0 - 26.0) {
                            bits.push(Bit(16.0, y, size, wt, wt == 600, std::mem::take(&mut dot), s));
                            y += 19.0;
                        }
                    }
                    y += 9.0;
                }
            }
        }
        (self.bits, self.tall, self.wide) = (bits, y, wide);
    }

    fn list(&mut self, u: &mut Ui, g: &Gfx, p: &Pal, a: R) {
        self.lay(g, a.w);
        let (x, w) = (a.x + 20.0, a.w - 40.0);
        g.text(&format!("What's New In {}", update::ver()), r(x, a.y + 4.0, w, 28.0), 18.0, 600, p.text, Al::L);
        let v = r(a.x, a.y + 42.0, a.w, a.h - 42.0 - 64.0);
        let most = (self.tall - v.h).max(0.0);
        self.scroll = (self.scroll - u.wheel * 60.0).clamp(0.0, most);
        let sy = u.ease(id("scroll"), self.scroll, 22.0);
        g.clip(v);
        for Bit(dx, y, size, wt, lit, dot, t) in &self.bits {
            let y = v.y + y - sy;
            if *dot {
                g.fill(r(x + 2.0, y + 7.5, 4.0, 4.0), 2.0, p.acc);
            }
            g.text(t, r(x + dx, y, w - dx, 19.0), *size, *wt, if *lit { p.text } else { p.sub }, Al::L);
        }
        g.unclip();
        if most > 0.0 {
            let h = (v.h * v.h / self.tall).max(30.0);
            g.fill(r(a.right() - 8.0, v.y + (v.h - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, p.faint);
        }
        let (y, half) = (a.bottom() - 54.0, (w - 10.0) / 2.0);
        if u.main_button(g, p, id("done"), r(x, y, half, 34.0), "Done") {
            self.out.push(Cmd::NewsDone);
        }
        if u.button(g, p, id("all"), r(x + half + 10.0, y, half, 34.0), "All Versions", true) {
            self.out.push(Cmd::Web(format!("{}/releases", update::HOME)));
        }
    }

    fn draw(&mut self, u: &mut Ui, g: &Gfx, p: &Pal, a: R) {
        if self.was.is_some() {
            return self.list(u, g, p, a);
        }
        let Some(n) = &self.up.new else { return };
        let (x, w) = (a.x + 20.0, a.w - 40.0);
        g.text(&format!("DockDesk {} Is Here", n.ver), r(x, a.y + 4.0, w, 26.0), 18.0, 600, p.text, Al::L);
        g.text(&format!("You have {}", update::ver()), r(x, a.y + 30.0, w, 18.0), 12.5, 400, p.sub, Al::L);
        for (i, l) in n.notes.iter().take(4).enumerate() {
            let y = a.y + 58.0 + i as f32 * LINE;
            g.fill(r(x + 2.0, y + 10.0, 4.0, 4.0), 2.0, p.acc);
            g.text(l, r(x + 16.0, y, w - 16.0, LINE), 13.0, 400, p.text, Al::L);
        }
        let y = a.bottom() - 54.0;
        if let St::Loading(k) = self.up.st {
            let k = u.ease(id("load"), k, 14.0);
            g.text("Downloading", r(x, y - 4.0, w, 20.0), 12.5, 400, p.sub, Al::L);
            g.text(&format!("{:.0}%", k * 100.0), r(x, y - 4.0, w, 20.0), 12.5, 400, p.sub, Al::R);
            g.fill(r(x, y + 22.0, w, 6.0), 3.0, p.field);
            g.fill(r(x, y + 22.0, (w * k).max(6.0), 6.0), 3.0, p.acc);
            return;
        }
        let half = (w - 10.0) / 2.0;
        if let St::Failed(why) = self.up.st {
            g.text(why, r(x, y - 24.0, w, 20.0), 12.5, 400, p.sub, Al::L);
        }
        if u.main_button(g, p, id("go"), r(x, y, half, 34.0), if matches!(self.up.st, St::Failed(_)) { "Try Again" } else { "Update" }) {
            self.out.push(Cmd::Update);
        }
        if u.button(g, p, id("later"), r(x + half + 10.0, y, half, 34.0), "Later", true) {
            self.out.push(Cmd::NewsDone);
        }
    }
}

impl News {
    fn with(sheet: Sheet, size: (f32, f32)) -> Self {
        let ui = Ui { mx: -1.0, my: -1.0, ..Default::default() };
        let still = Sp::default();
        Self {
            win: None,
            sheet,
            size,
            ui,
            ink: Ink::default(),
            logo: (0, None),
            card: still,
            rise: true,
            fly: still,
            t: 0.0,
            start: 1.0,
            glide: None,
            corner: (0, 0),
            spot: (0, 0),
            wait: 0,
            over: false,
        }
    }
    pub fn new(cx: &Cx) -> Self {
        let n = cx.up.new.as_ref().map_or(0, |n| n.notes.len().min(4)) as f32;
        let h = BAR + 54.0 + n * LINE + if n > 0.0 { 12.0 } else { 0.0 } + 66.0;
        Self::with(Sheet { up: cx.up.clone(), ..Default::default() }, (W, h))
    }
    pub fn changes(cx: &Cx, was: &str) -> Self {
        let mut s = Sheet { was: Some(was.into()), ..Default::default() };
        s.lay(&cx.g, WIDE);
        // no taller than what fits in the settings as they open
        let h = (BAR + 46.0 + s.tall + 70.0).min(530.0);
        Self::with(s, (WIDE, h))
    }
    // it takes the place of another one
    pub fn after(mut self, mut old: Self) -> Self {
        self.card = old.card;
        old.drop_win();
        self
    }
    // it's about the version that runs now
    pub fn old(&self) -> bool {
        self.sheet.was.is_some()
    }
    pub fn close(&mut self) {
        (self.over, self.rise) = (true, true);
    }
    pub fn closing(&self) -> bool {
        self.over
    }
    pub fn gone(&self) -> bool {
        self.over && self.win.is_none() && self.card.x == 0.0
    }
    // it's on top of the settings that are closing
    pub fn leaving(&self) -> bool {
        self.wait > 0 && self.win.is_some()
    }
    fn drop_win(&mut self) {
        self.land();
        if let Some(w) = self.win.take() {
            unsafe {
                let _ = DestroyWindow(w.surf.h);
            }
        }
    }
    fn land(&mut self) {
        if let Some(q) = self.glide.take() {
            crate::shut(q.surf.h);
        }
    }
    pub fn event(&mut self, g: &Gfx, m: u32, w: usize, l: isize) {
        if let Some(q) = &mut self.win {
            q.event(g, m, w, l);
        }
    }
    // it was put somewhere else by hand
    pub fn moved(&mut self) {
        if let (Some(w), true) = (&self.win, self.fly.x == 0.0) {
            let at = w.at();
            self.corner = (at[0], at[1]);
        }
    }

    // its place in a window of that size, all in pixels
    fn fit(&self, w: i32, h: i32, s: f32) -> [i32; 4] {
        let (bar, far) = ((BAR * s) as i32, (12.0 * s) as i32);
        let (cw, ch) = (((self.size.0 * s) as i32).min(w - 2 * far), ((self.size.1 * s) as i32).min(h - bar - far));
        [(w - cw) / 2, bar + (h - bar - ch) / 2, cw, ch]
    }
    pub fn home(&self, w: &Win) -> (i32, i32) {
        let (at, c) = (w.at(), self.fit(w.surf.w as i32, w.surf.ht as i32, w.s));
        (at[0] + c[0] + c[2] / 2, at[1] + c[1] + c[3] / 2)
    }

    // into a window of its own, at the corner or right where it was in the settings
    fn part(&mut self, cx: &mut Cx, from: bool) -> Result<()> {
        let mut w = Win::new(cx, crate::NEWS, "DockDesk", self.size.0, self.size.1)?;
        let at = w.at();
        self.corner = (at[0], at[1]);
        self.fly.set(from as u8 as f32);
        self.wait = if from { LEAVE } else { 0 };
        (self.t, self.start) = (0.0, 1.0);
        let (g, c, sheet) = (cx.g.clone(), cx.cfg.calm(), &mut self.sheet);
        let walls = cx.lend();
        if from {
            still(w.surf.h);
            w.stay(true);
            let spot = (self.spot.0 - at[2] / 2, self.spot.1 - at[3] / 2);
            if let Some(b) = walls.now.as_ref().filter(|_| !c.plain) {
                w.want = true;
                w.frame(&g, &c, &walls, 0.016, |u, p, a| sheet.draw(u, &g, p, a));
                self.glide = w.pic.take().and_then(|p| Glide::new(cx, &w, p, spot, self.corner).ok());
                if let Some(q) = &mut self.glide {
                    q.draw(&g, &c, b, 1.0, false);
                    crate::show(q.surf.h, false);
                }
            }
            if self.glide.is_none() {
                w.plain = crate::STAY - 2;
                w.put(spot.0, spot.1);
            }
        }
        w.frame(&g, &c, &walls, 0.016, |u, p, a| sheet.draw(u, &g, p, a));
        cx.keep(walls);
        if self.glide.is_none() {
            w.show(false);
        }
        self.win = Some(w);
        Ok(())
    }
    // the settings are about to close
    pub fn leave(&mut self, cx: &mut Cx) {
        if self.win.is_none() && !self.over && self.card.x > 0.5 {
            if let Err(e) = self.part(cx, true) {
                crate::log(&format!("news: {e}"));
                self.close();
            }
        }
    }

    // home: its place in the settings, while they're open
    pub fn step(&mut self, cx: &mut Cx, dt: f32, home: Option<(i32, i32)>) -> bool {
        self.sheet.up = cx.up.clone();
        self.spot = home.unwrap_or(self.spot);
        if home.is_none() {
            self.card.set(0.0);
        }
        match (&mut self.win, home) {
            (w, _) if self.over => {
                self.card.to = 0.0;
                w.iter_mut().for_each(|w| w.hide());
            }
            // once it has landed the one in the settings is under it, and it can go
            (Some(w), Some(_)) => {
                (self.fly.to, self.rise) = (1.0, false);
                if self.fly.rest() {
                    self.card.to = 1.0;
                }
                if self.card.rest() && self.card.x == 1.0 {
                    // its blur would darken the one below while it fades
                    w.plain = 1;
                    w.hide();
                }
            }
            (Some(w), None) => {
                w.stay(false);
            }
            (None, Some(_)) => self.card.to = 1.0,
            (None, None) => {
                if let Err(e) = self.part(cx, false) {
                    crate::log(&format!("news: {e}"));
                    self.close();
                }
                return true;
            }
        }
        let mut mv = self.card.step(dt, 24.0);
        let back = home.is_none() && !self.over;
        if back && self.glide.is_some() {
            self.glide(cx, dt);
            cx.out.append(&mut self.sheet.out);
            return true;
        }
        // called back on its way: the real one goes on from there
        let mut handed = self.glide.is_some();
        if let Some(w) = &mut self.win {
            let was = self.fly.x;
            if !back {
                self.wait = 0;
                mv |= self.fly.step(dt, 15.0);
                (self.t, self.start) = (0.0, self.fly.x);
            } else if was > 0.0 {
                mv = true;
                (self.t, self.fly) = way(&mut self.wait, self.t, self.start, dt);
            }
            if was != self.fly.x || was > 0.0 {
                let (at, k) = (w.at(), self.fly.x);
                let go = |a: i32, b: i32| mix(a as f32, b as f32, k).round() as i32;
                let to = (go(self.corner.0, self.spot.0 - at[2] / 2), go(self.corner.1, self.spot.1 - at[3] / 2));
                if to != (at[0], at[1]) {
                    w.put(to.0, to.1);
                }
            }
            let (g, sheet) = (cx.g.clone(), &mut self.sheet);
            let walls = cx.lend();
            mv |= w.frame(&g, &cx.cfg.calm(), &walls, dt, |u, p, a| sheet.draw(u, &g, p, a));
            cx.keep(walls);
            if std::mem::take(&mut handed) {
                w.show(false);
            }
            if w.gone() {
                self.drop_win();
                self.fly.set(0.0);
            }
            // landed isn't done yet, the one in the settings has to take over
            mv |= home.is_some();
            self.land();
        }
        cx.out.append(&mut self.sheet.out);
        mv
    }

    // the way back to the corner, in a window of its own
    fn glide(&mut self, cx: &mut Cx, dt: f32) {
        let (Some(q), Some(w)) = (&mut self.glide, &mut self.win) else { return };
        let (g, c, sheet) = (cx.g.clone(), cx.cfg.calm(), &mut self.sheet);
        let walls = cx.lend();
        if self.fly.x > 0.0 {
            (self.t, self.fly) = way(&mut self.wait, self.t, self.start, dt);
            if self.fly.x == 0.0 {
                q.end = crate::STAY;
            }
            if let Some(b) = &walls.now {
                // the one in the settings has a shadow until it's taken out there
                q.draw(&g, &c, b, self.fly.x, self.wait <= LEAVE - 2);
            }
        }
        let mut over = false;
        if q.end > 0 {
            w.frame(&g, &c, &walls, dt, |u, p, a| sheet.draw(u, &g, p, a));
            if q.end == crate::STAY {
                w.show(false);
            }
            q.end -= 1;
            over = q.end == 0;
        }
        cx.keep(walls);
        if over {
            self.land();
        }
    }

    // for the settings: what the mouse and the keys do is for the popup, only the bar of the settings stays theirs
    pub fn take(&mut self, u: &mut Ui) {
        if self.over {
            return;
        }
        let v = &mut self.ui;
        (v.mx, v.my, v.down, v.wheel) = (u.mx, u.my, u.down, std::mem::take(&mut u.wheel));
        v.keys = std::mem::take(&mut u.keys);
        u.chars.clear();
        if u.my >= BAR {
            (v.hit, v.rel) = (u.hit, u.rel);
            (u.mx, u.my, u.act) = (-1.0, -1.0, 0);
            (u.down, u.hit, u.rel, u.dbl) = (false, false, false, false);
        }
    }

    pub fn card(&mut self, f: &Surf, g: &Gfx, c: &Cfg, dt: f32, u: &mut Ui) {
        let s = g.scale();
        let k = self.card.x.clamp(0.0, 1.0);
        let dim = if self.win.is_some() && !self.over { k.max(self.fly.x) } else { k };
        if dim > 0.0 {
            f.pen(g, || g.fill(r(0.0, 0.0, f.w as f32 / s, f.ht as f32 / s), 0.0, [0.0, 0.0, 0.0, 0.42 * dim]));
        }
        let v = &mut self.ui;
        (v.dt, v.moving, v.hand) = (dt, false, false);
        if k > 0.0 {
            let n = (LOGO * s).round() as i32;
            if self.logo.0 != n {
                self.logo = (n, desk::logo(g, n));
            }
            let q = self.fit(f.w as i32, f.ht as i32, s).map(|v| v as f32 / s);
            let a = r(q[0], q[1] + if self.rise { (1.0 - k) * 14.0 } else { 0.0 }, q[2], q[3]);
            // nothing shows through, that would only be the settings' own text
            g.even.set(1.0);
            g.glass(f, a, c.bend(), c.mode, c.look(), 1.0, None, k, 0.45);
            g.even.set(0.0);
            let (p, inking) = self.ink.pal(c, 0.2, 1.0, dt);
            let (v, sheet, logo) = (&mut self.ui, &mut self.sheet, self.logo.1.as_ref());
            v.moving |= inking;
            let busy = matches!(sheet.up.st, St::Loading(_)) && sheet.was.is_none();
            if !busy && (v.hit && !a.has(v.mx, v.my) || v.keys.contains(&0x1b)) {
                sheet.out.push(Cmd::NewsDone);
            }
            f.pen(g, || {
                g.layer(a, k);
                if win::bar(v, g, &p, a, "DockDesk", logo, true, false).is_some() {
                    sheet.out.push(Cmd::NewsDone);
                }
                sheet.draw(v, g, &p, r(a.x, a.y + BAR, a.w, a.h - BAR));
                g.unlayer();
            });
        }
        let v = &mut self.ui;
        u.moving |= v.moving;
        u.hand |= v.hand;
        v.done();
    }
    pub fn said(&mut self, out: &mut Vec<Cmd>) {
        out.append(&mut self.sheet.out);
    }
}
