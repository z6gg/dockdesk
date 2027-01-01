use crate::anim::mix;
use crate::cfg::*;
use crate::desk;
use crate::dock::{ext, isle, CURVE, EXT_H, EXT_W, INTROS, ISLE_H, ISLE_W, MINIS, MINI_MAX, MINI_MIN};
use crate::gfx::*;
use crate::news::News;
use crate::ui::*;
use crate::update::{self, St};
use crate::win::Win;
use crate::{Cmd, Cx};
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const PAGES: [(&str, &str); 6] =
    [("Dock", "\u{E8A9}"), ("Size And Place", "\u{E9A6}"), ("Appearance", "\u{E790}"), ("Context Menu", "\u{E8FD}"), ("System", "\u{E770}"), ("About", "\u{E946}")];
const ABOUT: usize = 5;

// the tabs of each page
const TABS: [&[&str]; 6] = [
    &["General", "Name", "Tabs", "Icons"],
    &["Icons", "Size", "Scrolling", "Place"],
    &["Background", "Glass", "Edges", "Colors", "Animation", "Profiles"],
    &["On A Dock", "On An Icon", "On A Tab", "Add Settings"],
    &[],
    &[],
];

pub struct Settings {
    pub win: Win,
    // the dock whose own settings are shown
    pub dock: usize,
    page: usize,
    tab: &'static str,
    turn: f32,
    // the same for just what's below the tabs
    swap: f32,
    scroll: f32,
    tall: f32,
    // the color wheel that's open
    wheel: u64,
    hint: &'static str,
    find: String,
    name: String,
    logo: Option<ID2D1Bitmap1>,
}

pub const HUES: [&str; 3] = ["Wallpaper", "Windows", "Custom"];

// one column of rows: a label on the left, whatever it controls on the right
struct Col<'a> {
    u: &'a mut Ui,
    g: &'a Gfx,
    p: &'a Pal,
    x: f32,
    y: f32,
    w: f32,
    ch: bool,
    find: &'a str,
    page: &'static str,
    tab: &'static str,
    // the page's name still has to be written above what was found on it
    head: bool,
    any: bool,
    wheel: u64,
}

impl Col<'_> {
    // rows that aren't what's searched for don't exist; false when it's one of those
    fn want(&mut self, t: &str, sub: &str) -> bool {
        if self.find.is_empty() {
            return true;
        }
        let all = format!("{t} {sub} {}", self.page).to_lowercase();
        if !self.find.to_lowercase().split_whitespace().all(|w| all.contains(w)) {
            return false;
        }
        self.any = true;
        if std::mem::take(&mut self.head) {
            self.g.text(self.page, r(self.x, self.y + 8.0, self.w, 24.0), 12.5, 600, self.p.sub, Al::L);
            self.y += 34.0;
        }
        true
    }
    // a name above a few rows
    fn label(&mut self, t: &str) {
        if self.find.is_empty() {
            self.g.text(t, r(self.x, self.y + 14.0, self.w, 24.0), 12.5, 600, self.p.sub, Al::L);
            self.y += 40.0;
        }
    }
    fn row(&mut self, t: &str, sub: &str) -> Option<R> {
        self.row_if(t, sub, true)
    }
    fn row_if(&mut self, t: &str, sub: &str, can: bool) -> Option<R> {
        if !self.want(t, sub) {
            return None;
        }
        let e = self.u.ease(id(t) ^ 7, if can { 1.0 } else { 0.4 }, 24.0);
        let h = if sub.is_empty() { 44.0 } else { 56.0 };
        let a = r(self.x, self.y, self.w, h);
        let tw = self.w - 60.0;
        if sub.is_empty() {
            self.g.text(t, a, 14.0, 400, alpha(self.p.text, e), Al::L);
        } else {
            self.g.text(t, r(a.x, a.y + 9.0, tw, 20.0), 14.0, 400, alpha(self.p.text, e), Al::L);
            self.g.text(sub, r(a.x, a.y + 29.0, tw, 18.0), 12.0, 400, alpha(self.p.sub, e), Al::L);
        }
        self.y += h;
        self.g.fill(r(self.x, self.y - 1.0, self.w, 1.0), 0.0, self.p.line);
        Some(a)
    }
    fn toggle(&mut self, t: &str, sub: &str, v: &mut bool) -> bool {
        self.toggle_if(t, sub, v, true)
    }
    // is it in that list; in a page of its own so the names can be those of other rows
    fn listed(&mut self, t: &str, sub: &str, key: &str, l: &mut Vec<String>, inside: bool) {
        let Some(a) = self.row(t, sub) else { return };
        let was = l.iter().any(|k| k == key) == inside;
        let mut on = was;
        self.u.toggle(self.g, self.p, id(key) ^ 0x3e9, a, &mut on, true);
        if on != was {
            l.retain(|k| k != key);
            if on == inside {
                l.push(key.into());
            }
            self.ch = true;
        }
    }
    // greyed out while something else makes it pointless
    fn toggle_if(&mut self, t: &str, sub: &str, v: &mut bool, can: bool) -> bool {
        let Some(a) = self.row_if(t, sub, can) else {
            return false;
        };
        let c = self.u.toggle(self.g, self.p, id(t), a, v, can);
        self.ch |= c;
        c
    }
    #[allow(clippy::too_many_arguments)]
    fn slide(&mut self, t: &str, v: &mut f32, lo: f32, hi: f32, def: f32, step: f32, show: impl Fn(f32) -> String) {
        let Some(a) = self.row(t, "") else { return };
        let w = (a.w * 0.44).clamp(120.0, 300.0).floor();
        self.g.text(&show(*v), r(a.right() - w - 78.0, a.y, 66.0, a.h), 13.0, 400, self.p.sub, Al::R);
        self.ch |= self.u.slider(self.g, self.p, id(t), r(a.right() - w, a.y + 10.0, w, 24.0), v, lo, hi, def, step);
    }
    // a swatch that opens into the wheel
    fn colour(&mut self, t: &str, v: &mut u32) {
        let Some(a) = self.row(t, "") else { return };
        let b = r(a.right() - 40.0, a.y + 10.0, 40.0, 24.0);
        if self.u.click(id(t), a) {
            self.wheel = if self.wheel == id(t) { 0 } else { id(t) };
        }
        self.g.fill(b, 8.0, hex(*v, 1.0));
        self.g.stroke(b.grow(-0.5), 8.0, self.p.faint, 1.0);
        let k = self.u.ease(id(t) ^ 1, (self.wheel == id(t)) as u8 as f32, 20.0);
        if k > 0.005 {
            let h = 172.0 * k;
            let z = r(self.x, self.y, self.w, h);
            let was = self.u.area;
            self.u.area = Some(was.map_or(z, |o| {
                let (t, b) = (o.y.max(z.y), o.bottom().min(z.bottom()));
                r(z.x, t, z.w, (b - t).max(0.0))
            }));
            self.g.clip(z);
            self.g.layer(z, k);
            self.ch |= self.u.wheel(self.g, self.p, id(t) ^ 2, r(self.x + 2.0, self.y + 12.0, self.w - 4.0, 148.0), v);
            self.g.unlayer();
            self.g.unclip();
            self.u.area = was;
            self.y += h;
        }
    }
    fn button(&mut self, t: &str, sub: &str, name: &str) -> bool {
        let Some(a) = self.row(t, sub) else {
            return false;
        };
        self.push(t, a, a.right(), name).0
    }
    // a button that ends at x, and where it begins
    fn push(&mut self, key: &str, a: R, x: f32, name: &str) -> (bool, f32) {
        let w = self.g.width(name, 13.0, 600).ceil() + 30.0;
        let b = r(x - w, a.y + (a.h - 30.0) / 2.0, w, 30.0);
        (self.u.button(self.g, self.p, id(key) ^ id(name), b, name, true), x - w)
    }
    // one of several, on as many lines as it takes
    fn choose(&mut self, t: &str, names: &[&str], v: &mut usize) -> bool {
        if !self.want(t, &names.join(" ")) {
            return false;
        }
        self.g.text(t, r(self.x, self.y, self.w, 40.0), 14.0, 400, self.p.text, Al::L);
        self.y += 40.0;
        let (mut x, mut ch) = (self.x, false);
        for (i, n) in names.iter().enumerate() {
            let w = (self.g.width(n, 13.0, 600).ceil() + 28.0).min(self.w);
            if x > self.x && x + w > self.x + self.w {
                x = self.x;
                self.y += 40.0;
            }
            let b = r(x, self.y, w, 34.0);
            let key = id(t) + 9 + i as u64 * 4;
            if self.u.click(key, b) && *v != i {
                *v = i;
                ch = true;
            }
            let o = self.u.over(b) as u8 as f32;
            let o = self.u.ease(key, o, 30.0);
            let on = self.u.ease(key ^ 1, (*v == i) as u8 as f32, 26.0);
            self.g.fill(b, 9.0, alpha(self.p.field, 1.0 - on));
            self.g.fill(b, 9.0, alpha(self.p.hover, o * (1.0 - on)));
            self.g.fill(b, 9.0, alpha(self.p.acc, on));
            let ink = [0, 1, 2, 3].map(|j| mix(self.p.text[j], self.p.on_acc[j], on));
            self.g.text(n, r(b.x + 8.0, b.y, b.w - 16.0, b.h), 13.0, 600, ink, Al::M);
            x += w + 8.0;
        }
        self.y += 46.0;
        self.g.fill(r(self.x, self.y - 1.0, self.w, 1.0), 0.0, self.p.line);
        self.ch |= ch;
        ch
    }
    // is this part of the page to be seen; a search goes through all of them
    fn on(&self, tab: &str) -> bool {
        !self.find.is_empty() || self.tab == tab
    }
    fn tabs(&mut self, names: &[&'static str]) -> bool {
        let (mut x, mut ch, was) = (self.x, false, self.tab);
        let all: Vec<R> = names
            .iter()
            .map(|n| {
                let w = self.g.width(n, 13.0, 600).ceil() + 26.0;
                if x > self.x && x + w > self.x + self.w {
                    x = self.x;
                    self.y += 34.0;
                }
                let b = r(x, self.y, w, 30.0);
                x += w + 4.0;
                b
            })
            .collect();
        let at = all[names.iter().position(|n| *n == was).unwrap_or(0)];
        let y0 = all[0].y;
        let pill = r(self.x + self.u.ease(id("tab x"), at.x - self.x, 26.0), y0 + self.u.ease(id("tab y"), at.y - y0, 26.0), self.u.ease(id("tab w"), at.w, 26.0), at.h);
        self.g.fill(pill, 9.0, self.p.sel);
        for (n, b) in names.iter().zip(all) {
            let key = id(n) ^ id("tab");
            if self.u.click(key, b) && *n != was {
                (self.tab, ch) = (n, true);
            }
            let o = (self.u.over(b) && *n != was) as u8 as f32;
            let o = self.u.ease(key, o, 30.0);
            let on = self.u.ease(key ^ 1, (*n == was) as u8 as f32, 26.0);
            self.g.fill(b, 9.0, alpha(self.p.hover, o * (1.0 - on)));
            self.g.text(n, b, 13.0, 600, alpha(self.p.text, 0.62 + 0.38 * on), Al::M);
        }
        self.y += 40.0;
        ch
    }
}

fn px(v: f32) -> String {
    format!("{v:.0} px")
}
fn pct(v: f32) -> String {
    format!("{:.0}%", v * 100.0)
}
fn spot(v: f32) -> String {
    match (v * 100.0).round() as i32 {
        0 => "Left".into(),
        50 => "Center".into(),
        100 => "Right".into(),
        n => format!("{n}%"),
    }
}

// looks to start from
fn ready() -> Vec<(&'static str, Cfg)> {
    let d = Cfg { docks: vec![], ..Cfg::default() };
    let set = |mode: usize, f: &dyn Fn(&mut Cfg, &mut Look)| {
        let mut c = Cfg { mode, radius: 22.0, shadow: 0.35, labels: false, ..d.clone() };
        let mut l = look(mode);
        f(&mut c, &mut l);
        c.looks[mode] = l;
        c
    };
    vec![
        ("Default", d.clone()),
        ("Glass", set(GLASS, &|_, l| (l.opacity, l.blur, l.frost, l.depth) = (0.24, 22.0, 0.0, 29.0))),
        ("Smoke", set(ACRYLIC, &|_, l| (l.opacity, l.blur) = (0.5, 55.0))),
        ("Milk", set(ACRYLIC, &|_, l| (l.color, l.opacity, l.blur) = (0xf7f7fa, 0.62, 50.0))),
        ("Clear Glass", set(GLASS, &|c, l| (l.opacity, l.blur, l.refract, c.radius) = (0.08, 3.0, 46.0, 26.0))),
        ("Frosted Glass", set(GLASS, &|_, l| (l.frost, l.blur, l.opacity) = (0.45, 22.0, 0.24))),
    ]
}

// a key that works from anywhere, as Windows calls it
fn key_name(vk: u32) -> String {
    if vk == 0x5b {
        return "Win".into();
    }
    unsafe {
        let ext = matches!(vk, 0x21..=0x28 | 0x2c..=0x2e) as u32;
        let mut b = [0u16; 40];
        let n = GetKeyNameTextW(((MapVirtualKeyW(vk, MAPVK_VK_TO_VSC) << 16) | ext << 24) as i32, &mut b);
        String::from_utf16_lossy(&b[..n as usize])
    }
}

impl Settings {
    pub fn new(cx: &Cx) -> Result<Self> {
        let win = Win::new(cx, crate::SETS, "DockDesk", 780.0, 600.0)?;
        Ok(Self {
            logo: desk::logo(&cx.g, (56.0 * win.s).round() as i32),
            win,
            dock: cx.cfg.at,
            page: 0,
            tab: "",
            turn: 1.0,
            swap: 1.0,
            scroll: 0.0,
            tall: 0.0,
            wheel: 0,
            hint: "",
            find: String::new(),
            name: String::new(),
        })
    }

    // nobody is pressing keys for it any more
    pub fn unrecord(&mut self) {
        if self.win.ui.focus == id("key") {
            self.win.ui.focus = 0;
        }
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32, mut news: Option<&mut News>) -> bool {
        let g = cx.g.clone();
        self.dock = self.dock.min(cx.cfg.docks.len() - 1);
        cx.cfg.turn(self.dock);
        let look = cx.cfg.clone();
        let mut c = cx.cfg.clone();
        let (mut tab, mut swap) = (self.tab, self.swap);
        let (mut page, mut turn, mut scroll, mut tall, mut wheel, mut hint) = (self.page, self.turn, self.scroll, self.tall, self.wheel, self.hint);
        let (mut find, mut name, mut dock) = (std::mem::take(&mut self.find), std::mem::take(&mut self.name), self.dock);
        let me = self.win.surf.h;
        let (upd, logo, can) = (cx.up.clone(), self.logo.clone(), cx.can);
        let mut out = vec![];
        let mut ch = false;
        let walls = cx.lend();
        let mv = self.win.frame_with(&g, &look.calm(), &walls, dt, news.as_deref_mut(), |u, p, a| {
            // pages on the left; only their icons when there's little room
            let slim = u.ease(id("slim"), (a.w < 600.0) as u8 as f32, 18.0);
            let sw = mix(192.0, 56.0, slim);
            if u.keys.contains(&0x46) && held(0x11) && slim < 0.5 {
                u.keys.clear();
                u.focus = id("find");
                u.edit = Some(Edit::new(&find, 13.5, 400, true));
            }
            if slim < 0.5 {
                let was = find.clone();
                u.field(&g, p, id("find"), r(10.0, a.y + 6.0, sw - 16.0, 34.0), &mut find, "Search");
                if was != find {
                    scroll = 0.0;
                    u.jump(id("scroll"), 0.0);
                }
            }
            let y0 = a.y + mix(50.0, 6.0, slim);
            let seek = !find.trim().is_empty();
            if let Some(i) = u.nav(&g, p, look.acc_on, &PAGES, page, seek, r(10.0, y0, sw - 16.0, 0.0), slim) {
                page = i;
                turn = 0.0;
                (tab, swap) = ("", 1.0);
                // the marked tab starts out where it belongs
                [id("tab x"), id("tab y")].map(|k| u.jump(k, 0.0));
                scroll = 0.0;
                wheel = 0;
                find.clear();
                (u.focus, u.edit) = (0, None);
                u.jump(id("scroll"), 0.0);
            }

            if let Some(n) = &upd.new {
                let b = r(10.0, y0 + ABOUT as f32 * 40.0, sw - 16.0, 36.0);
                g.fill(r(b.x + mix(b.w - 20.0, 26.0, slim), b.y + mix(14.5, 6.0, slim), 7.0, 7.0), 3.5, p.acc);
                let b = r(10.0, a.bottom() - 48.0, sw - 16.0, 34.0);
                let t = format!("Update To {}", n.ver);
                if u.main_button(&g, p, id("nav up"), b, if slim < 0.5 { &t } else { "" }) {
                    (page, turn, tab, swap, scroll, wheel) = (ABOUT, 0.0, "", 1.0, 0.0, 0);
                    find.clear();
                    (u.focus, u.edit) = (0, None);
                    u.jump(id("scroll"), 0.0);
                }
                if slim >= 0.5 {
                    g.glyph("\u{E896}", b, 14.0, p.on_acc);
                }
            }

            let v = r(sw + 12.0, a.y, a.w - sw - 12.0, a.h);
            let most = (tall - v.h).max(0.0);
            if u.over(v) && u.wheel != 0.0 {
                scroll -= u.wheel * 70.0;
            }
            scroll = scroll.clamp(0.0, most);
            let sy = u.ease(id("scroll"), scroll, 22.0);
            turn = (turn + dt * 7.0).min(1.0);
            swap = (swap + dt * 7.0).min(1.0);
            u.moving |= turn < 1.0 || swap < 1.0;
            let e = 1.0 - (1.0 - turn).powi(3);
            u.area = Some(v);
            g.clip(v);
            g.layer(v, e);
            let top = v.y + 4.0 - sy + (1.0 - e) * 12.0;
            let seek = find.trim().to_string();
            // the glass has its own settings only while it's glass
            let tabs: Vec<&'static str> = TABS[page].iter().copied().filter(|t| *t != "Glass" || c.mode == GLASS).collect();
            if !tabs.contains(&tab) {
                tab = tabs.first().copied().unwrap_or("");
            }
            let mut k =
                Col { tab, u, g: &g, p, x: v.x + 12.0, y: top, w: (v.w - 36.0).min(620.0).floor(), ch: false, find: &seek, page: "", head: true, any: false, wheel };
            let list = if seek.is_empty() { page..page + 1 } else { 0..PAGES.len() };
            if seek.is_empty() {
                g.text(PAGES[page].0, r(k.x, k.y, k.w, 40.0), 20.0, 600, p.text, Al::L);
                for (i, (on, t, cmd)) in [(can.0, "\u{E7A7}", Cmd::Undo), (can.1, "\u{E7A6}", Cmd::Redo)].into_iter().enumerate() {
                    let b = r(k.x + k.w - 68.0 + i as f32 * 36.0, k.y + 5.0, 32.0, 30.0);
                    let key = id("undo") + i as u64 * 8;
                    if on && k.u.click(key, b) {
                        out.push(cmd);
                    }
                    let o = (on && k.u.over(b)) as u8 as f32;
                    let (o, a) = (k.u.ease(key, o, 26.0), k.u.ease(key ^ 1, if on { 1.0 } else { 0.3 }, 20.0));
                    g.fill(b, 8.0, alpha(p.hover, o));
                    g.glyph(t, b, 14.0, alpha(p.text, a));
                }
                k.y += 46.0;
                if !tabs.is_empty() && k.tabs(&tabs) {
                    tab = k.tab;
                    (swap, scroll, k.wheel) = (0.0, 0.0, 0);
                    k.u.jump(id("scroll"), 0.0);
                    k.u.moving = true;
                }
            }
            let e = 1.0 - (1.0 - swap).powi(3);
            g.layer(v, e);
            let up = (1.0 - e) * 8.0;
            k.y += up;
            for at in list {
                (k.page, k.head) = (PAGES[at].0, true);
                match at {
                    0 => {
                        let many = c.docks.len() > 1;
                        if k.on("General") {
                            if let Some(b) = k.row("Docks", "These settings are for all, a dock's own menu is for that one") {
                                let (hit, x) = k.push("docks", b, b.right(), "New Dock");
                                if hit {
                                    out.push(Cmd::NewDock);
                                }
                                if many && k.push("docks", b, x - 8.0, "Remove").0 {
                                    out.push(Cmd::DelDock(dock));
                                }
                            }
                        }
                        if many && (k.on("General") || k.on("Name")) {
                            let names: Vec<String> = (0..c.docks.len()).map(|i| c.dock(i).title.clone()).collect();
                            let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
                            let was = k.ch;
                            k.choose("Dock To Change", &names, &mut dock);
                            k.ch = was;
                        }
                        if k.on("General") {
                            k.toggle("Desktop Mode", "Icons stay on the desktop, and only the ones you drag into a dock are in it", &mut c.desk);
                            if k.button("Reset Desktop Mode", "Puts the icons that are in docks back where they were on the desktop", "Reset") {
                                out.push(Cmd::Home);
                            }
                            k.toggle("Minidock", "This dock is one small button. A click opens it, a click anywhere else closes it", &mut c.d.mini);
                            if c.d.mini {
                                k.choose("Minidock Style", &MINIS, &mut c.d.mini_mode);
                                let def = c.icon.clamp(MINI_MIN, MINI_MAX);
                                k.slide("Minidock Size", &mut c.d.mini_size, MINI_MIN, MINI_MAX, def, 2.0, px);
                                if c.d.mini_mode != 2 {
                                    k.choose("Button Icons", &["By Size", "2 x 2", "3 x 3"], &mut c.d.mini_grid);
                                }
                                if c.d.mini_mode != 0 {
                                    k.toggle("Match Dock Length", "The closed minidock is as long as the opened one", &mut c.mini_match);
                                }
                                if c.d.mini_mode == 1 {
                                    k.toggle("Extend When Open", "The opened dock hangs from the screen's edge too", &mut c.ext_open);
                                }
                                let long = c.mini_match;
                                if c.d.mini_mode == 1 {
                                    let d = &mut c.d;
                                    let [w, h, n, x, y] = ext(if d.mini_size > 0.0 { d.mini_size } else { def });
                                    for (t, v, (lo, hi), def) in
                                        [("Extension Width", &mut d.ext_w, EXT_W, w), ("Extension Height", &mut d.ext_h, EXT_H, h)].into_iter().skip(long as usize)
                                    {
                                        let was = if *v > 0.0 { *v } else { def };
                                        let mut now = was;
                                        k.slide(t, &mut now, lo, hi, def, 2.0, px);
                                        if now != was {
                                            *v = if now == def { 0.0 } else { now };
                                        }
                                    }
                                    let turns = [
                                        ("Extension Corners", &mut d.ext_round, 60.0, n),
                                        ("Curve Width", &mut d.ext_curve, CURVE.1, x),
                                        ("Curve Depth", &mut d.ext_deep, CURVE.1, y),
                                    ];
                                    for (t, v, hi, def) in turns {
                                        let was = v.unwrap_or(def);
                                        let mut now = was;
                                        k.slide(t, &mut now, CURVE.0, hi, def, 1.0, px);
                                        if now != was {
                                            *v = Some(now).filter(|n| *n != def);
                                        }
                                    }
                                }
                                if c.d.mini_mode == 2 {
                                    let d = &mut c.d;
                                    let z = if d.mini_size > 0.0 { d.mini_size } else { def };
                                    let n = if d.tabs_on { d.tabs[d.tab].items.len() } else { d.tabs.iter().map(|t| t.items.len()).sum() };
                                    // as big as its icons need until it's set to something else
                                    let (w0, h0) = (isle(z, n.clamp(1, 4) as f32).round(), z);
                                    for (t, v, (lo, hi), def) in
                                        [("Island Width", &mut d.isle_w, ISLE_W, w0), ("Island Height", &mut d.isle_h, ISLE_H, h0)].into_iter().skip(long as usize)
                                    {
                                        let was = if *v > 0.0 { *v } else { def };
                                        let mut now = was;
                                        k.slide(t, &mut now, lo, hi, def, 2.0, px);
                                        if now != was {
                                            *v = if now == def { 0.0 } else { now };
                                        }
                                    }
                                }
                                let mut on = c.hover();
                                if k.toggle("Open On Hover", "Minidocks open when the mouse is on them, and close when it leaves", &mut on) {
                                    c.mini_hover = on;
                                    c.all().for_each(|d| d.hover = None);
                                }
                                k.toggle("Launch From Preview", "A click on an icon in a closed minidock opens it right away", &mut c.mini_click);
                                let times = |v: f32| format!("{v:.1}x");
                                let secs = |v: f32| format!("{v:.2} s");
                                k.slide("Opening Speed", &mut c.mini_in, 0.2, 3.0, 1.0, 0.1, times);
                                k.slide("Closing Speed", &mut c.mini_out, 0.2, 3.0, 1.0, 0.1, times);
                                if on {
                                    k.slide("Opening Delay", &mut c.mini_soon, 0.0, 2.0, 0.1, 0.05, secs);
                                    k.slide("Closing Delay", &mut c.mini_late, 0.0, 2.0, 0.35, 0.05, secs);
                                }
                            }
                        }
                        if k.on("Name") {
                            k.toggle("Show The Name", "Double click it on the dock to change it", &mut c.d.title_on);
                            if let Some(b) = k.row("Name", "") {
                                let w = (b.w * 0.5).min(240.0).floor();
                                k.ch |= k.u.field(&g, p, id("name"), r(b.right() - w, b.y + 6.0, w, 32.0), &mut c.d.title, "Desktop");
                            }
                            k.slide("Name Size", &mut c.name_size, 10.0, 30.0, 14.0, 1.0, px);
                            k.slide("Name Gap To Icons", &mut c.name_near, 0.0, 60.0, 9.0, 1.0, px);
                            k.slide("Name Gap To Edge", &mut c.name_edge, 0.0, 60.0, 9.0, 1.0, px);
                            k.slide("Name Position", &mut c.name_x, 0.0, 1.0, 0.5, 0.01, spot);
                            let tabs = c.d.tabs_on;
                            k.toggle_if(
                                "Name Beside Tabs",
                                if tabs { "On the right, while there's room for both in one row" } else { "Needs tabs" },
                                &mut c.name_row,
                                tabs,
                            );
                            k.toggle("Name Below Icons", "For extensions and islands at the top edge of the screen", &mut c.name_low);
                            k.choose("Name Background", &["Full", "None", "Only The Name"], &mut c.name_back);
                            if c.name_back == 2 {
                                k.slide("Name Corner Radius", &mut c.name_round, 0.0, 30.0, 10.0, 1.0, px);
                            }
                        }
                        if k.on("Tabs") {
                            k.toggle("Tabs", "Below the name. Right click one to manage them", &mut c.d.tabs_on);
                            let on = c.d.tabs_on;
                            k.toggle_if("Auto-Hide Tabs", "They slide out when the mouse is at the dock's top edge", &mut c.d.tabs_hide, on);
                            k.slide("Tab Size", &mut c.tab_k, 0.7, 2.0, 1.0, 0.05, pct);
                        }
                        if k.on("Icons") {
                            let mut on = c.labels();
                            if k.toggle("Names Under Icons", "", &mut on) {
                                c.labels = on;
                                c.all().for_each(|d| d.labels = None);
                            }
                            let on = !on;
                            k.toggle_if("Names On Hover", if on { "" } else { "The names are already under the icons" }, &mut c.tips, on);
                            k.toggle("Single-Click Open", "", &mut c.single);
                            k.toggle("Shake To Drop Icons", "Shake a dock hard enough and its icons fall down. A click puts them back", &mut c.shake);
                        }
                    }
                    1 => {
                        let d = Cfg::default();
                        if k.on("Icons") {
                            k.slide("Icon Size", &mut c.icon, 20.0, 128.0, d.icon, 2.0, px);
                            k.slide("Icon Spacing", &mut c.gap, 2.0, 60.0, d.gap, 1.0, px);
                            k.slide("Dock Padding", &mut c.pad, 0.0, 40.0, d.pad, 1.0, px);
                        }
                        if k.on("Size") {
                            k.toggle("Fit All Items", "It gets as many rows as its icons need, and never has to scroll", &mut c.d.fit);
                            k.toggle("Resizing", "Drag any edge or corner of the dock", &mut c.sizing);
                            k.toggle("Snap Size To Icons", "", &mut c.size_snap);
                        }
                        if k.on("Scrolling") {
                            k.toggle("Always Scroll Sideways", "When there are more icons than fit", &mut c.side);
                            let on = !c.side;
                            k.toggle_if("Sideways With One Row", "Docks with more rows scroll up and down", &mut c.side_one, on);
                        }
                        if k.on("Place") {
                            if k.toggle("Screen Edges Only", "Docks and the task manager can't be anywhere but at the top, left, right or bottom", &mut c.edge_snap) {
                                c.edges();
                            }
                            k.toggle("Snap To Grid", "Lines show up while a dock is moved, and it keeps to them", &mut c.grid_on);
                            if c.grid_on {
                                k.slide("Grid Blocks", &mut c.grid_n, 4.0, 60.0, d.grid_n, 2.0, |v| format!("{v:.0} wide"));
                            }
                            k.slide("Edge Distance", &mut c.margin, 0.0, 60.0, d.margin, 1.0, px);
                            let mut on = c.locked();
                            if k.toggle("Lock In Place", "Can't be moved or resized", &mut on) {
                                c.locked = on;
                                c.all().for_each(|d| d.locked = None);
                            }
                        }
                    }
                    2 => {
                        if k.on("Background") {
                            k.choose("Style", &["Solid", "Acrylic", "Liquid Glass"], &mut c.mode);
                        }
                        let m = c.mode;
                        let d = crate::cfg::look(m);
                        let l = &mut c.looks[m];
                        if k.on("Background") {
                            k.colour("Background Color", &mut l.color);
                            let mut t = 1.0 - l.opacity;
                            k.slide("Transparency", &mut t, 0.0, 1.0, 1.0 - d.opacity, 0.01, pct);
                            l.opacity = 1.0 - t;
                            k.slide("Blur", &mut l.blur, 0.0, 100.0, d.blur, 1.0, px);
                            k.slide("Saturation", &mut l.sat, 0.0, 2.5, d.sat, 0.01, pct);
                            k.slide("Brightness", &mut l.bright, 0.3, 1.8, d.bright, 0.01, pct);
                            if k.button("Reset Style", "", "Reset") {
                                *l = d.clone();
                                k.ch = true;
                            }
                        }
                        if m == GLASS && k.on("Glass") {
                            k.slide("Tint", &mut l.tint, 0.0, 1.0, d.tint, 0.01, pct);
                            k.slide("Frost", &mut l.frost, 0.0, 1.0, d.frost, 0.01, pct);
                            k.slide("Refraction", &mut l.refract, 0.0, 100.0, d.refract, 1.0, px);
                            k.slide("Edge Depth", &mut l.depth, 4.0, 90.0, d.depth, 1.0, px);
                            k.slide("Color Split", &mut l.disp, 0.0, 1.0, d.disp, 0.01, pct);
                            k.slide("Highlight", &mut l.spec, 0.0, 1.5, d.spec, 0.01, pct);
                            k.toggle("Light Follows Dock", "The reflection moves with the dock, as if the light stood still", &mut l.roam);
                            if l.roam {
                                k.slide("Light Movement", &mut l.swing, 0.2, 3.0, d.swing, 0.1, |v| format!("{v:.1}x"));
                            }
                            if !l.roam {
                                k.slide("Light Direction", &mut l.angle, 0.0, 360.0, d.angle, 1.0, |v| format!("{v:.0}\u{b0}"));
                            }
                        }
                        if k.on("Edges") {
                            k.slide("Corner Radius", &mut c.radius, 0.0, 60.0, Cfg::default().radius, 1.0, px);
                            k.slide("Shadow", &mut c.shadow, 0.0, 1.0, Cfg::default().shadow, 0.01, pct);
                            let mut on = c.d.line.unwrap_or(l.line);
                            if k.toggle("Outline", "A line around the dock and the menus", &mut on) {
                                l.line = on;
                                c.docks.iter_mut().chain([&mut c.d]).for_each(|d| d.line = None);
                            }
                            if on {
                                k.slide("Outline Strength", &mut l.border, 0.05, 1.0, d.border, 0.01, pct);
                                k.slide("Outline Width", &mut l.line_w, 0.5, 8.0, d.line_w, 0.5, |v| format!("{v:.1} px"));
                                k.toggle("Custom Outline Color", "", &mut l.line_own);
                                if l.line_own {
                                    k.colour("Outline Color", &mut l.line_c);
                                }
                            }
                        }
                        if k.on("Colors") {
                            let t = "Less shows through the settings, menus and popups. Off, they look just like the dock";
                            k.toggle("Easy To Read Settings", t, &mut c.plain);
                            k.toggle("Easy To Read Task Manager", "The same for the task manager", &mut c.plain_tasks);
                            k.toggle("Accent Color", "On the selected tab, the outline, groups, highlights and switches", &mut c.acc_on);
                            if c.acc_on {
                                k.choose("Accent Color From", &HUES, &mut c.acc_from);
                                if c.acc_from > 1 {
                                    k.colour("Color", &mut c.acc);
                                }
                            }
                        }
                        if k.on("Animation") {
                            k.toggle("Start Animation", "With Windows, or whenever the app starts. Hiding and showing the dock only fades", &mut c.intro);
                            if k.choose("Animation", &INTROS, &mut c.kind) {
                                out.push(Cmd::Replay);
                            }
                            if k.button("See It", "", "Play") {
                                out.push(Cmd::Replay);
                            }
                            k.slide("Delay At Startup", &mut c.delay, 0.0, 20.0, 3.0, 0.5, |v| format!("{v:.1} s"));
                            k.slide("Animation Speed", &mut c.speed, 0.4, 2.0, 1.0, 0.05, |v| format!("{v:.2}x"));
                        }
                        if k.on("Profiles") {
                            if let Some(b) = k.row("Save Current Look", "Sizes, background, colors and the start animation") {
                                let (hit, x) = k.push("save", b, b.right(), "Save");
                                let w = (b.w * 0.34).clamp(90.0, 190.0).floor();
                                k.u.field(&g, p, id("prof"), r(x - w - 8.0, b.y + 12.0, w, 32.0), &mut name, "Name");
                                if hit {
                                    let n = match k.u.edit.as_ref().filter(|_| k.u.focus == id("prof")) {
                                        Some(e) => e.text(),
                                        _ => name.clone(),
                                    };
                                    let n = if n.trim().is_empty() { format!("Profile {}", c.profs.len() + 1) } else { n.trim().to_string() };
                                    let set = c.style();
                                    match c.profs.iter_mut().find(|q| q.name == n) {
                                        Some(q) => q.set = set,
                                        _ => c.profs.push(Prof { name: n, set }),
                                    }
                                    name.clear();
                                    (k.u.focus, k.u.edit) = (0, None);
                                    k.ch = true;
                                }
                            }
                        }
                        let (mut wear, mut del) = (None, None);
                        for i in 0..if k.on("Profiles") { c.profs.len() } else { 0 } {
                            let (n, on) = (c.profs[i].name.clone(), look.profs.get(i).is_some_and(|q| look.wears(&q.set)));
                            if let Some(b) = k.row(&n, if on { "In Use" } else { "" }) {
                                let key = format!("prof {i}");
                                let (hit, x) = k.push(&key, b, b.right(), "Delete");
                                if hit {
                                    del = Some(i);
                                }
                                if !on {
                                    let (hit, x) = k.push(&key, b, x - 8.0, "Use");
                                    if hit {
                                        wear = Some(c.profs[i].set.clone());
                                    }
                                    if k.push(&key, b, x - 8.0, "Update").0 {
                                        c.profs[i].set = c.style();
                                        k.ch = true;
                                    }
                                }
                            }
                        }
                        if k.on("Profiles") {
                            k.label("Ready Made");
                        }
                        for (n, q) in if k.on("Profiles") { ready() } else { vec![] } {
                            let mut set = q.style();
                            // where the name goes isn't part of these
                            if let Some(s) = set.as_object_mut() {
                                s.retain(|k, _| !k.starts_with("name_"));
                            }
                            let on = look.wears(&set);
                            if let Some(b) = k.row(n, if on { "In Use" } else { "" }) {
                                if !on && k.push(n, b, b.right(), "Use").0 {
                                    wear = Some(set);
                                }
                            }
                        }
                        if let Some(s) = wear {
                            c.wear(&s);
                            k.ch = true;
                        }
                        if let Some(i) = del {
                            c.profs.remove(i);
                            k.ch = true;
                        }
                    }
                    // its names are all over the other pages, so a search only finds them when it's for a menu
                    3 if seek.is_empty() || ["menu", "context", "click"].iter().any(|w| seek.to_lowercase().contains(w)) => {
                        use crate::items;
                        for (i, t) in ["On A Dock", "On An Icon", "On A Tab"].into_iter().enumerate() {
                            if k.on(t) {
                                k.label(["Right-click on an empty spot of a dock", "Right-click on an icon or a group", "Right-click on a tab"][i]);
                                for (n, sub) in items::HAS[i] {
                                    k.listed(n, sub, &items::key(i, n), &mut c.menu_hide, false);
                                }
                            }
                        }
                        if k.on("Add Settings") {
                            for (n, _, l) in &items::MORE {
                                k.label(n);
                                for (t, _) in *l {
                                    k.listed(t, "", t, &mut c.menu_more, true);
                                }
                            }
                        }
                        if !(c.menu_hide.is_empty() && c.menu_more.is_empty()) && k.button("Reset Context Menu", "All of it back to how it came", "Reset") {
                            c.menu_hide.clear();
                            c.menu_more.clear();
                            k.ch = true;
                        }
                    }
                    3 => {}
                    4 => {
                        if k.toggle("Start With Windows", "", &mut c.auto) {
                            desk::autostart(c.auto);
                        }
                        if let Some(b) = k.row("Settings Shortcut", if hint.is_empty() { "Works from anywhere" } else { hint }) {
                            let on = k.u.focus == id("key");
                            let t = if on {
                                "Press The Keys"
                            } else if c.key.is_empty() {
                                "None"
                            } else {
                                &c.key
                            };
                            let w = g.width(t, 13.0, 600).ceil() + 34.0;
                            let q = r(b.right() - w, b.y + 12.0, w, 32.0);
                            if k.u.button(&g, p, id("keybtn"), q, t, true) {
                                k.u.focus = if on { 0 } else { id("key") };
                                k.u.edit = None;
                            } else if on && k.u.hit && !k.u.over(q) {
                                k.u.focus = 0;
                            }
                            if on {
                                g.stroke(q.grow(-0.5), 8.0, p.acc, 1.2);
                                let mods = [(0x11, "Ctrl", MOD_CONTROL.0), (0x12, "Alt", MOD_ALT.0), (0x10, "Shift", MOD_SHIFT.0), (0x5b, "Win", MOD_WIN.0)];
                                // from the keyboard itself, or the plain way when that can't be had
                                let now: u32 = mods.iter().filter(|m| held(m.0)).map(|m| m.2).sum();
                                let l: Vec<(u32, u32)> = std::mem::take(&mut k.u.keys).into_iter().map(|vk| (now, vk)).chain(std::mem::take(&mut k.u.combos)).collect();
                                for (down, vk) in l.into_iter().filter(|l| l.0 != 0 || !matches!(l.1, 0x10..=0x12 | 0x5c)) {
                                    let held: Vec<_> = mods.iter().filter(|m| down & m.2 != 0).collect();
                                    match vk {
                                        0x5b if down == 0 => {
                                            (c.key, c.key_mod, c.key_vk) = (key_name(vk), 0, vk);
                                            k.u.focus = 0;
                                            hint = "Start won't open with it any more. Backspace removes it";
                                            k.ch = true;
                                        }
                                        0x10..=0x12 | 0x5b | 0x5c => {}
                                        0x1b => k.u.focus = 0,
                                        0x08 | 0x2e if held.is_empty() => {
                                            (c.key, c.key_mod, c.key_vk) = (String::new(), 0, 0);
                                            k.u.focus = 0;
                                            hint = "";
                                            k.ch = true;
                                        }
                                        _ if held.is_empty() && !(0x70..=0x87).contains(&vk) => hint = "Add Ctrl, Alt, Shift or Win to it",
                                        _ => {
                                            let mut n: Vec<String> = held.iter().map(|m| m.1.to_string()).collect();
                                            n.push(key_name(vk));
                                            (c.key, c.key_mod, c.key_vk) = (n.join(" + "), held.iter().map(|m| m.2).sum(), vk);
                                            k.u.focus = 0;
                                            hint = "Backspace removes it";
                                            k.ch = true;
                                        }
                                    }
                                }
                            }
                        }
                        let mut sys = !c.own_tasks;
                        k.toggle("Windows Task Manager", "Opens the one Windows uses on this PC, instead of the one built in here", &mut sys);
                        c.own_tasks = !sys;
                        if c.own_tasks {
                            k.choose("Task Manager Style", &crate::tasks::STYLES, &mut c.tasks_mode);
                        }
                        if k.button("Task Manager", "", "Open") {
                            out.push(Cmd::Tasks);
                        }
                    }
                    _ => {
                        if seek.is_empty() {
                            if let Some(b) = &logo {
                                g.bmp(b, r(k.x, k.y + 2.0, 56.0, 56.0), 1.0);
                            }
                            g.text("DockDesk", r(k.x + 72.0, k.y + 8.0, k.w - 72.0, 24.0), 17.0, 600, p.text, Al::L);
                            g.text(&format!("Version {}", update::ver()), r(k.x + 72.0, k.y + 32.0, k.w - 72.0, 20.0), 13.0, 400, p.sub, Al::L);
                            k.y += 74.0;
                        }
                        let (say, act, cmd) = match (&upd.st, &upd.new) {
                            (St::Loading(k), _) => (format!("Downloading, {:.0}%", k * 100.0), "", Cmd::Nothing),
                            (St::Checking, _) => ("Looking for a newer version".into(), "", Cmd::Nothing),
                            (St::Failed(e), Some(_)) => (e.to_string(), "Try Again", Cmd::Update),
                            (St::Failed(e), None) => (e.to_string(), "Try Again", Cmd::Check),
                            (_, Some(n)) => (format!("Version {} is available", n.ver), "Update", Cmd::Update),
                            (St::Latest, _) => ("This is the newest version".into(), "Check For Updates", Cmd::Check),
                            _ => ("See if there's a newer version".into(), "Check For Updates", Cmd::Check),
                        };
                        if let Some(b) = k.row("Updates", &say) {
                            if act == "Update" {
                                let w = g.width(act, 13.0, 600).ceil() + 34.0;
                                if k.u.main_button(&g, p, id("up go"), r(b.right() - w, b.y + 13.0, w, 30.0), act) {
                                    out.push(cmd);
                                }
                            } else if !act.is_empty() && k.push("Updates", b, b.right(), act).0 {
                                out.push(cmd);
                            }
                        }
                        k.toggle("Auto-Check Updates", "Every half an hour. Nothing is installed without asking", &mut c.updates);
                        if k.button("What's New", "The changes in this version", "Open") {
                            out.push(Cmd::Changes(String::new()));
                        }
                        for (t, sub, to) in
                            [("Source Code", "Free and open, under the GNU GPL v3", ""), ("Report A Problem", "Or ask for something that's missing", "/issues")]
                        {
                            if k.button(t, sub, "Open") {
                                out.push(Cmd::Web(format!("{}{to}", update::HOME)));
                            }
                        }
                    }
                }
            }
            if !seek.is_empty() && !k.any {
                g.text("No setting by that name", r(k.x, v.y, k.w, 120.0), 14.0, 400, p.faint, Al::M);
            }
            g.unlayer();
            tall = k.y - up - top + 28.0;
            ch = k.ch;
            wheel = k.wheel;
            g.unlayer();
            g.unclip();
            u.area = None;
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                let o = u.over(v) as u8 as f32;
                let o = u.ease(id("bar on"), o, 12.0);
                g.fill(r(a.right() - 8.0, v.y + (v.h - 6.0 - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, alpha(p.faint, o));
            }
        });
        cx.keep(walls);
        (self.page, self.turn, self.scroll, self.tall, self.wheel, self.hint) = (page, turn, scroll, tall, wheel, hint);
        (self.find, self.name, self.dock) = (find, name, dock);
        (self.tab, self.swap) = (tab, swap);
        crate::keys::record((self.win.ui.focus == id("key")).then_some(me));
        if ch {
            c.share(&look.d);
            cx.cfg = c;
            cx.out.push(Cmd::Changed);
        }
        cx.out.extend(out);
        if let Some(n) = news {
            n.said(&mut cx.out);
        }
        mv
    }
}
