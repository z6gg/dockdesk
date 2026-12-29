use crate::anim::*;
use crate::cfg::Tab;
use crate::desk::{self, Ent};
use crate::gfx::*;
use crate::menu::Entry;
use crate::ui::*;
use crate::{Cmd, Cx};
use std::collections::HashMap;
use windows::core::Result;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const TITLE: f32 = 32.0;
const CHIP: f32 = 28.0;
const LABEL: f32 = 18.0;

struct It {
    name: String,
    x: Sp,
    y: Sp,
    // there (1) or not (0), also its size while it appears
    a: Sp,
    hov: Sp,
    press: Sp,
    put: bool,
    gone: bool,
}

struct Chip {
    x: Sp,
    y: Sp,
    w: Sp,
    hov: Sp,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Hit {
    Out,
    // 1 left, 2 top, 4 right, 8 bottom
    Edge(u8),
    Item(String),
    Chip(usize),
    Title,
    Empty,
}

enum Grab {
    No,
    Move { ox: f32, oy: f32 },
    Size { edge: u8, from: R, mx: f32, my: f32 },
    Item { key: String, ox: f32, oy: f32, sx: f32, sy: f32, live: bool },
    Chip { i: usize, ox: f32, sx: f32, live: bool },
}

#[derive(Clone, PartialEq)]
pub enum What {
    Title,
    Chip(usize),
    Item(String),
}

struct Swap {
    old: Vec<String>,
    dir: f32,
    t: Sp,
}

pub struct Dock {
    pub surf: Surf,
    pub s: f32,
    org: (i32, i32),
    x: Sp,
    y: Sp,
    w: Sp,
    h: Sp,
    top: Sp,
    title: Sp,
    tabs: Sp,
    scroll: Sp,
    bar: Sp,
    pub vis: Sp,
    its: HashMap<String, It>,
    chips: Vec<Chip>,
    pill: (Sp, Sp, Sp),
    swap: Option<Swap>,
    grab: Grab,
    edit: Option<(What, Edit)>,
    pub hot: Hit,
    hot_t: f32,
    tip: Sp,
    tip_at: (Sp, Sp, Sp),
    tip_text: String,
    mx: f32,
    my: f32,
    opened: bool,
    rgn: (R, bool),
    intro: Option<(f32, bool)>,
    pub drop: Option<String>,
    pub ready: bool,
    track: bool,
}

pub fn dpi(px: f32, py: f32) -> f32 {
    unsafe {
        let m = MonitorFromPoint(POINT { x: px as i32, y: py as i32 }, MONITOR_DEFAULTTONEAREST);
        let (mut a, mut b) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut a, &mut b);
        a as f32 / 96.0
    }
}

pub fn work(px: f32, py: f32) -> RECT {
    unsafe {
        let m = MonitorFromPoint(POINT { x: px as i32, y: py as i32 }, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        i.rcWork
    }
}

impl Dock {
    pub fn new(cx: &Cx) -> Result<Self> {
        let v = desk::screen();
        // one line short of the screen, or Windows and other docks take it for a fullscreen app
        let (w, h) = (v.right - v.left, v.bottom - v.top - 1);
        let hwnd = crate::window(crate::DOCK, WS_POPUP, WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, v.left, v.top, w, h, desk::progman())?;
        let surf = cx.g.surf(hwnd, w as u32, h as u32, false)?;
        let z = Sp::default();
        Ok(Self {
            surf,
            s: 1.0,
            org: (v.left, v.top),
            x: z,
            y: z,
            w: z,
            h: z,
            top: z,
            title: z,
            tabs: z,
            scroll: z,
            bar: z,
            vis: z,
            its: HashMap::new(),
            chips: vec![],
            pill: (z, z, z),
            swap: None,
            grab: Grab::No,
            edit: None,
            hot: Hit::Out,
            hot_t: 0.0,
            tip: z,
            tip_at: (z, z, z),
            tip_text: String::new(),
            mx: -1.0,
            my: -1.0,
            opened: false,
            rgn: (R::default(), false),
            intro: None,
            drop: None,
            ready: false,
            track: false,
        })
    }

    // screens were added, removed or changed
    pub fn rescreen(&mut self, cx: &mut Cx) {
        let v = desk::screen();
        let (w, h) = (v.right - v.left, v.bottom - v.top - 1);
        self.org = (v.left, v.top);
        unsafe {
            let _ = SetWindowPos(self.surf.h, None, v.left, v.top, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        self.surf.size(&cx.g, w as u32, h as u32);
        self.rgn.1 = false;
        self.rescale();
        self.settle(cx);
    }

    // --- layout

    fn pads(&self, cx: &Cx) -> f32 {
        cx.cfg.pad
    }
    fn cell(&self, cx: &Cx) -> (f32, f32) {
        let c = &cx.cfg;
        let k = c.icon + c.gap;
        if c.labels {
            (k.max(82.0), k + LABEL)
        } else {
            (k, k)
        }
    }
    fn mid(&self) -> (f32, f32) {
        ((self.x.to + self.w.to / 2.0) * self.s + self.org.0 as f32, (self.y.to + self.h.to / 2.0) * self.s + self.org.1 as f32)
    }
    fn area(&self) -> R {
        let (x, y) = self.mid();
        let a = work(x, y);
        let s = self.s;
        r((a.left - self.org.0) as f32 / s, (a.top - self.org.1) as f32 / s, (a.right - a.left) as f32 / s, (a.bottom - a.top) as f32 / s)
    }
    fn title_text(&self, cx: &Cx) -> String {
        match &self.edit {
            Some((What::Title, e)) => e.text(),
            _ => cx.cfg.title.clone(),
        }
    }
    fn chip_text(&self, cx: &Cx, i: usize) -> String {
        match &self.edit {
            Some((What::Chip(j), e)) if *j == i => e.text(),
            _ => cx.cfg.tabs[i].name.clone(),
        }
    }

    // the tabs under the name: as many beside each other as fit, but never fewer than two
    fn chip_rects(&self, cx: &Cx, w: f32) -> (Vec<R>, f32) {
        let gap = 4.0;
        let room = w - 2.0 * self.pads(cx) - 8.0;
        let ws: Vec<f32> = (0..cx.cfg.tabs.len()).map(|i| (cx.g.width(&self.chip_text(cx, i), 13.0, 600) + 24.0).clamp(40.0, 190.0).min(room)).collect();
        let (mut out, mut y, mut i) = (vec![], 0.0, 0);
        while i < ws.len() {
            let mut n = 1;
            let mut t = ws[i];
            while i + n < ws.len() && t + gap + ws[i + n] <= room {
                t += gap + ws[i + n];
                n += 1;
            }
            let mut row = ws[i..i + n].to_vec();
            if n == 1 && i + 1 < ws.len() {
                let (a, b, half) = (ws[i], ws[i + 1], (room - gap) / 2.0);
                row = if a < half {
                    vec![a, room - gap - a]
                } else if b < half {
                    vec![room - gap - b, b]
                } else {
                    vec![half, half]
                };
                n = 2;
            }
            let mut x = 4.0;
            for k in row {
                out.push(r(x, y, k, CHIP));
                x += k + gap;
            }
            y += CHIP + gap;
            i += n;
        }
        (out, y - gap)
    }

    // whole size and the height above the icons, for a number of columns and rows
    fn outer(&self, cx: &Cx, cols: f32, rows: f32) -> (f32, f32, f32) {
        let c = &cx.cfg;
        let (cw, ch) = self.cell(cx);
        let p = self.pads(cx);
        let mut w = 2.0 * p + cols * cw;
        if c.title_on {
            w = w.max(cx.g.width(&self.title_text(cx), 14.0, 600).min(420.0) + 2.0 * p + 24.0);
        }
        if c.tabs_on {
            w = w.max(150.0);
        }
        let mut top = 0.0;
        if c.title_on {
            top += TITLE;
        }
        if c.tabs_on {
            top += self.chip_rects(cx, w).1 + 8.0 + if c.title_on { 0.0 } else { 4.0 };
        }
        (w, 2.0 * p + top + rows * ch, top)
    }

    pub fn rect(&self) -> R {
        r(self.x.x, self.y.x, self.w.x.max(1.0), self.h.x.max(1.0))
    }
    fn goal(&self) -> R {
        r(self.x.to, self.y.to, self.w.to, self.h.to)
    }

    fn fit(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
        let a = self.area();
        (x.min(a.right() - w).max(a.x), y.min(a.bottom() - h).max(a.y))
    }

    // new goals after anything changed its size; edges it's stuck to stay where they are
    pub fn settle(&mut self, cx: &mut Cx) {
        if cx.cfg.cols <= 0.0 || matches!(self.grab, Grab::Size { .. }) {
            return;
        }
        let a = self.area();
        let (cw, ch) = self.cell(cx);
        // a big icon size can ask for more than the screen has
        cx.cfg.cols = cx.cfg.cols.min(((a.w - 2.0 * self.pads(cx)) / cw).floor()).max(1.0);
        let top = self.outer(cx, cx.cfg.cols, 1.0).2;
        cx.cfg.rows = cx.cfg.rows.min(((a.h - 2.0 * self.pads(cx) - top) / ch).floor()).max(1.0);
        let (w, h, top) = self.outer(cx, cx.cfg.cols, cx.cfg.rows);
        let (o, k, m) = (self.goal(), cx.cfg.stick, cx.cfg.margin);
        let x = if k & 1 != 0 {
            a.x + m
        } else if k & 4 != 0 {
            a.right() - m - w
        } else {
            o.x + (o.w - w) / 2.0
        };
        let y = if k & 2 != 0 {
            a.y + m
        } else if k & 8 != 0 {
            a.bottom() - m - h
        } else if o.mid().1 > a.mid().1 {
            o.bottom() - h
        } else {
            o.y
        };
        let (x, y) = self.fit(x, y, w, h);
        if self.intro.is_some() {
            return;
        }
        (self.x.to, self.y.to, self.w.to, self.h.to, self.top.to) = (x, y, w, h, top);
        self.keep(cx);
    }

    fn keep(&self, cx: &mut Cx) {
        cx.cfg.pos = Some((self.x.to * self.s + self.org.0 as f32, self.y.to * self.s + self.org.1 as f32));
        cx.dirty = true;
    }

    fn rescale(&mut self) {
        let (x, y) = self.mid();
        let n = dpi(x, y);
        if n != self.s {
            let k = self.s / n;
            for v in [&mut self.x, &mut self.y] {
                v.x *= k;
                v.to *= k;
            }
            self.s = n;
        }
    }

    fn view(&self, cx: &Cx) -> Vec<String> {
        let l = if cx.cfg.tabs_on { &cx.cfg.tabs[cx.cfg.tab].items } else { &cx.cfg.order };
        l.iter().filter(|k| self.its.get(*k).is_some_and(|i| !i.gone)).cloned().collect()
    }

    // columns, cell width and the height all rows need
    fn grid(&self, cx: &Cx, n: usize) -> (usize, f32, f32) {
        let (cw, ch) = self.cell(cx);
        let room = (self.w.to - 2.0 * self.pads(cx)).max(1.0);
        let cols = ((room / cw + 0.02).floor() as usize).max(1);
        (cols, room / cols as f32, n.div_ceil(cols) as f32 * ch)
    }
    fn body(&self, cx: &Cx) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        r(d.x + p, d.y + p + self.top.x, (d.w - 2.0 * p).max(0.0), (d.h - 2.0 * p - self.top.x).max(0.0))
    }
    fn slack(&self, cx: &Cx) -> f32 {
        let need = self.grid(cx, self.view(cx).len()).2;
        (need - (self.h.to - 2.0 * self.pads(cx) - self.top.to)).max(0.0)
    }

    fn place(&mut self, cx: &Cx, jump: bool) {
        let keys = self.view(cx);
        let (cols, cw, _) = self.grid(cx, keys.len());
        let ch = self.cell(cx).1;
        for (i, k) in keys.iter().enumerate() {
            let it = self.its.get_mut(k).unwrap();
            (it.x.to, it.y.to) = ((i % cols) as f32 * cw + cw / 2.0, (i / cols) as f32 * ch + ch / 2.0);
            if jump || !it.put {
                it.x.set(it.x.to);
                it.y.set(it.y.to);
                it.put = true;
            }
        }
    }

    // --- what's on the desktop changed

    pub fn sync(&mut self, cx: &mut Cx, ents: Vec<Ent>) {
        let full = self.ready && self.slack(cx) < 1.0;
        for (k, it) in self.its.iter_mut() {
            if !ents.iter().any(|e| e.key == *k) {
                it.gone = true;
                it.a.to = 0.0;
            }
        }
        for e in &ents {
            let new = !self.its.contains_key(&e.key);
            let it = self.its.entry(e.key.clone()).or_insert(It {
                name: String::new(),
                x: Sp::default(),
                y: Sp::default(),
                a: Sp::default(),
                hov: Sp::default(),
                press: Sp::default(),
                put: false,
                gone: false,
            });
            it.name = e.name.clone();
            it.gone = false;
            if self.ready && self.intro.is_none() {
                it.a.to = 1.0;
            }
            if new && self.ready {
                // the file behind a name can be another one now
                cx.pics.remove(&e.key);
            }
            if !cx.cfg.order.contains(&e.key) {
                cx.cfg.order.push(e.key.clone());
                cx.dirty = true;
            }
            if !cx.cfg.tabs.iter().any(|t| t.items.contains(&e.key)) {
                let t = if self.ready { cx.cfg.tab } else { 0 };
                cx.cfg.tabs[t].items.push(e.key.clone());
                cx.dirty = true;
            }
        }
        // places of files that went away are remembered, up to a point
        let its = &self.its;
        for l in cx.cfg.tabs.iter_mut().map(|t| &mut t.items).chain([&mut cx.cfg.order]) {
            if l.len() > 400 {
                l.retain(|k| its.contains_key(k));
            }
        }
        if cx.cfg.cols <= 0.0 {
            let n = ents.len().max(1) as f32;
            cx.cfg.cols = (n * 2.6).sqrt().ceil().clamp(3.0, 12.0).min(n.max(1.0));
            cx.cfg.rows = (n / cx.cfg.cols).ceil().min(5.0);
        } else if full && cx.cfg.size_snap && self.slack(cx) > 1.0 {
            cx.cfg.rows += 1.0;
            self.settle(cx);
        }
        self.place(cx, false);
    }

    pub fn ents(&self) -> Vec<Ent> {
        self.its.iter().filter(|i| !i.1.gone).map(|(k, i)| Ent { key: k.clone(), name: i.name.clone() }).collect()
    }
    pub fn typing(&self) -> bool {
        self.edit.is_some()
    }

    pub fn show_all(&mut self, cx: &mut Cx) {
        let n = self.view(cx).len();
        let (cols, _, _) = self.grid(cx, n);
        cx.cfg.cols = cx.cfg.cols.round().max(1.0);
        cx.cfg.rows = (n.div_ceil(cols) as f32).max(1.0);
        self.settle(cx);
    }

    // --- coming in

    pub fn enter(&mut self, cx: &mut Cx, anim: bool) {
        self.ready = true;
        let pos = cx.cfg.pos;
        let v = desk::screen();
        let (px, py) = pos.unwrap_or(((v.right - v.left) as f32 / 2.0 + v.left as f32, 10.0));
        self.s = dpi(px + 40.0, py + 40.0);
        let (w, h, top) = self.outer(cx, cx.cfg.cols, cx.cfg.rows);
        (self.w.to, self.h.to) = (w, h);
        (self.x.to, self.y.to) = ((px - self.org.0 as f32) / self.s, (py - self.org.1 as f32) / self.s);
        if pos.is_none() {
            // the first time: at the bottom, in the middle
            let a = self.area();
            (self.x.to, self.y.to) = (a.x + (a.w - w) / 2.0, a.bottom() - h - cx.cfg.margin);
        }
        self.settle(cx);
        self.top.set(top);
        for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
            s.set(s.to);
        }
        self.title.set(cx.cfg.title_on as u8 as f32);
        self.tabs.set(cx.cfg.tabs_on as u8 as f32);
        self.place(cx, true);
        self.vis.to = 1.0;
        unsafe {
            let _ = ShowWindow(self.surf.h, SW_SHOWNA);
        }
        for it in self.its.values_mut() {
            it.a = if anim { Sp::at(0.0) } else { Sp { to: 1.0, ..Sp::at(0.0) } };
        }
        if anim {
            // a small round piece slides in from the nearest edge, then opens up into the dock
            let (g, a) = (self.goal(), self.area());
            let k = (cx.cfg.icon + cx.cfg.gap).min(g.h).min(g.w);
            let (x, y) = g.mid();
            let d = [x - a.x, y - a.y, a.right() - x, a.bottom() - y];
            let e = (0..4).min_by(|i, j| d[*i].total_cmp(&d[*j])).unwrap();
            let (sx, sy) = match e {
                0 => (a.x - k * 2.0, y),
                1 => (x, a.y - k * 2.0),
                2 => (a.right() + k * 2.0, y),
                _ => (x, a.bottom() + k * 2.0),
            };
            self.x = Sp { x: sx - k / 2.0, v: 0.0, to: x - k / 2.0 };
            self.y = Sp { x: sy - k / 2.0, v: 0.0, to: y - k / 2.0 };
            self.w.set(k);
            self.h.set(k);
            self.vis.set(1.0);
            self.title.set(0.0);
            self.tabs.set(0.0);
            self.intro = Some((0.0, false));
        }
    }

    pub fn show(&mut self, on: bool) {
        self.vis.to = on as u8 as f32;
        if on {
            unsafe {
                let _ = ShowWindow(self.surf.h, SW_SHOWNA);
            }
        }
    }

    fn intro_step(&mut self, cx: &mut Cx, dt: f32) {
        let Some((t, open)) = &mut self.intro else { return };
        *t += dt;
        let t = *t;
        if !*open && t > 0.72 {
            *open = true;
            let (w, h, _) = self.outer(cx, cx.cfg.cols, cx.cfg.rows);
            let (px, py) = cx.cfg.pos.unwrap_or_default();
            (self.w.to, self.h.to) = (w, h);
            (self.x.to, self.y.to) = ((px - self.org.0 as f32) / self.s, (py - self.org.1 as f32) / self.s);
            self.place(cx, true);
        }
        if t > 0.95 {
            self.title.to = cx.cfg.title_on as u8 as f32;
            self.tabs.to = cx.cfg.tabs_on as u8 as f32;
        }
        let keys = self.view(cx);
        for (i, k) in keys.iter().enumerate() {
            if t > 1.0 + i as f32 * 0.03 {
                self.its.get_mut(k).unwrap().a.to = 1.0;
            }
        }
        if t > 1.1 + keys.len() as f32 * 0.03 {
            self.intro = None;
            for it in self.its.values_mut().filter(|i| !i.gone) {
                it.a.to = 1.0;
            }
            self.settle(cx);
        }
    }

    // --- tabs

    pub fn go(&mut self, cx: &mut Cx, i: usize) {
        if i == cx.cfg.tab || i >= cx.cfg.tabs.len() {
            return;
        }
        let old = self.view(cx);
        let dir = if i > cx.cfg.tab { 1.0 } else { -1.0 };
        cx.cfg.tab = i;
        cx.dirty = true;
        self.scroll.set(0.0);
        if cx.cfg.tabs_on {
            self.swap = Some(Swap { old, dir, t: Sp { x: 0.0, v: 0.0, to: 1.0 } });
        }
        self.place(cx, true);
    }

    pub fn new_tab(&mut self, cx: &mut Cx) {
        let n = cx.cfg.tabs.len();
        cx.cfg.tabs_on = true;
        cx.cfg.tabs.push(Tab { name: format!("Tab {}", n + 1), items: vec![] });
        self.go(cx, n);
        self.start(cx, What::Chip(n));
        self.settle(cx);
    }

    pub fn del_tab(&mut self, cx: &mut Cx, i: usize) {
        if cx.cfg.tabs.len() < 2 {
            return;
        }
        let t = cx.cfg.tabs.remove(i);
        if i < self.chips.len() {
            self.chips.remove(i);
        }
        let to = i.saturating_sub(1);
        cx.cfg.tabs[to].items.extend(t.items);
        if cx.cfg.tab >= i {
            cx.cfg.tab = cx.cfg.tab.saturating_sub(1);
        }
        self.scroll.set(0.0);
        self.place(cx, true);
        self.settle(cx);
        cx.dirty = true;
    }

    pub fn to_tab(&mut self, cx: &mut Cx, key: &str, i: usize) {
        for t in cx.cfg.tabs.iter_mut() {
            t.items.retain(|k| k != key);
        }
        cx.cfg.tabs[i].items.push(key.into());
        cx.dirty = true;
    }

    // --- renaming in place

    pub fn start(&mut self, cx: &mut Cx, what: What) {
        self.finish(cx, true);
        let e = match &what {
            What::Title => {
                cx.cfg.title_on = true;
                Edit::new(&cx.cfg.title, 14.0, 600, true)
            }
            What::Chip(i) => Edit::new(&cx.cfg.tabs[*i].name, 13.0, 600, true),
            What::Item(k) => match self.its.get(k) {
                Some(i) => Edit::new(&i.name, 13.0, 400, true),
                _ => return,
            },
        };
        self.edit = Some((what, e));
        self.settle(cx);
        unsafe {
            let _ = SetForegroundWindow(self.surf.h);
            let _ = SetFocus(Some(self.surf.h));
        }
    }

    pub fn finish(&mut self, cx: &mut Cx, ok: bool) {
        let Some((what, e)) = self.edit.take() else { return };
        let t = e.text().trim().to_string();
        if ok && !t.is_empty() {
            match what {
                What::Title => cx.cfg.title = t,
                What::Chip(i) if i < cx.cfg.tabs.len() => cx.cfg.tabs[i].name = t,
                What::Item(k) => {
                    let shown = self.its.get(&k).map(|i| i.name.clone()).unwrap_or_default();
                    if let Some(to) = desk::renamed(&k, &shown, &t) {
                        // it keeps its place under the new name
                        for l in cx.cfg.tabs.iter_mut().map(|t| &mut t.items).chain([&mut cx.cfg.order]) {
                            l.iter_mut().filter(|x| **x == k).for_each(|x| *x = to.clone());
                        }
                        if let Some(mut it) = self.its.remove(&k) {
                            it.name = t;
                            self.its.insert(to.clone(), it);
                        }
                        if let Some(p) = cx.pics.remove(&k) {
                            cx.pics.insert(to.clone(), p);
                        }
                        desk::rename(k, to);
                    }
                }
                _ => {}
            }
            cx.dirty = true;
        }
        self.settle(cx);
    }

    pub fn key(&mut self, cx: &mut Cx, vk: u32) {
        if let Some((_, e)) = &mut self.edit {
            match e.key(vk) {
                Did::Done => self.finish(cx, true),
                Did::Cancel => self.finish(cx, false),
                Did::Typed => self.settle(cx),
                _ => {}
            }
        }
    }
    pub fn char(&mut self, cx: &mut Cx, c: char) {
        if let Some((_, e)) = &mut self.edit {
            if e.char(c) == Did::Typed {
                self.settle(cx);
            }
        }
    }

    // --- mouse

    fn chip_box(&self, cx: &Cx, i: usize) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        let c = &self.chips[i];
        r(d.x + p + c.x.x, d.y + p + 2.0 + TITLE * self.title.x + 4.0 * (1.0 - self.title.x) + c.y.x, c.w.x, CHIP)
    }
    fn title_box(&self, cx: &Cx) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        r(d.x + p + 8.0, d.y + p, d.w - 2.0 * p - 16.0, TITLE)
    }

    pub fn at(&self, cx: &Cx, mx: f32, my: f32) -> Hit {
        let d = self.rect();
        if !d.grow(7.0).has(mx, my) || self.vis.to < 0.5 {
            return Hit::Out;
        }
        if cx.cfg.sizing && !cx.cfg.locked {
            let near = |a: f32, b: f32, k: f32| (a - b).abs() < k;
            let mut e = near(mx, d.x, 7.0) as u8 | (near(my, d.y, 7.0) as u8) << 1 | (near(mx, d.right(), 7.0) as u8) << 2 | (near(my, d.bottom(), 7.0) as u8) << 3;
            if e != 0 {
                // corners reach further
                let k = 18.0;
                e |= near(mx, d.x, k) as u8 | (near(my, d.y, k) as u8) << 1;
                if e & 1 == 0 {
                    e |= (near(mx, d.right(), k) as u8) << 2
                }
                if e & 2 == 0 {
                    e |= (near(my, d.bottom(), k) as u8) << 3
                }
                return Hit::Edge(e);
            }
        }
        if !d.has(mx, my) {
            return Hit::Out;
        }
        if cx.cfg.title_on && self.title_box(cx).has(mx, my) {
            return Hit::Title;
        }
        if cx.cfg.tabs_on {
            if let Some(i) = (0..self.chips.len()).find(|i| self.chip_box(cx, *i).has(mx, my)) {
                return Hit::Chip(i);
            }
        }
        let b = self.body(cx);
        if b.has(mx, my) {
            let (hw, hh) = (cx.cfg.icon / 2.0 + 7.0, self.cell(cx).1 / 2.0 - 1.0);
            let (x, y) = (mx - b.x, my - b.y + self.scroll.x);
            for k in self.view(cx) {
                let i = &self.its[&k];
                if (i.x.to - x).abs() < hw.max(if cx.cfg.labels { 38.0 } else { 0.0 }) && (i.y.to - y).abs() < hh {
                    return Hit::Item(k);
                }
            }
        }
        Hit::Empty
    }

    fn dip(&self, l: isize) -> (f32, f32) {
        ((l & 0xffff) as i16 as f32 / self.s, (l >> 16 & 0xffff) as i16 as f32 / self.s)
    }

    pub fn cursor(&self) -> windows::core::PCWSTR {
        let e = match (&self.grab, &self.hot) {
            (Grab::Size { edge, .. }, _) => *edge,
            (Grab::No, Hit::Edge(e)) => *e,
            (Grab::Move { .. }, _) => return IDC_ARROW,
            (_, Hit::Title) if self.edit.as_ref().is_some_and(|e| e.0 == What::Title) => return IDC_IBEAM,
            _ => return IDC_ARROW,
        };
        match e {
            3 | 12 => IDC_SIZENWSE,
            6 | 9 => IDC_SIZENESW,
            1 | 4 => IDC_SIZEWE,
            _ => IDC_SIZENS,
        }
    }

    pub fn mouse(&mut self, cx: &mut Cx, l: isize) {
        let (mx, my) = self.dip(l);
        let fresh = (mx, my) != (self.mx, self.my);
        (self.mx, self.my) = (mx, my);
        if !self.track {
            self.track = true;
            unsafe {
                let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: self.surf.h,
                    dwHoverTime: 0,
                });
            }
        }
        if fresh {
            self.drag(cx);
        }
        if let Some((_, e)) = &mut self.edit {
            e.pull(mx, &cx.g);
        }
        self.point(cx);
    }

    fn point(&mut self, cx: &Cx) {
        let h = if self.intro.is_some() { Hit::Out } else { self.at(cx, self.mx, self.my) };
        if h != self.hot {
            self.hot = h;
            self.hot_t = 0.0;
        }
    }

    pub fn leave(&mut self) {
        self.track = false;
        if matches!(self.grab, Grab::No) {
            self.hot = Hit::Out;
            (self.mx, self.my) = (-1.0, -1.0);
        }
    }

    fn drag(&mut self, cx: &mut Cx) {
        let (mx, my) = (self.mx, self.my);
        match &mut self.grab {
            Grab::No => {}
            Grab::Move { ox, oy } => {
                let (x, y) = (mx - *ox, my - *oy);
                self.carry(cx, x, y);
            }
            Grab::Size { edge, from, mx: sx, my: sy } => {
                let (e, f, dx, dy) = (*edge, *from, mx - *sx, my - *sy);
                self.stretch(cx, e, f, dx, dy);
            }
            Grab::Item { key, sx, sy, live, .. } => {
                if !*live && (mx - *sx).hypot(my - *sy) > 6.0 {
                    *live = true;
                }
                if !*live {
                    return;
                }
                let key = key.clone();
                if !self.rect().grow(30.0).has(mx, my) && !key.starts_with("::") {
                    // out of the dock: from here on it's a normal drag to any other app
                    self.grab = Grab::No;
                    self.hot = Hit::Out;
                    cx.out.push(Cmd::DragOut(key));
                    return;
                }
                self.reorder(cx, &key);
            }
            Grab::Chip { i, ox, sx, live } => {
                if !*live && (mx - *sx).abs() > 6.0 {
                    *live = true;
                }
                if !*live {
                    return;
                }
                let (from, off) = (*i, *ox);
                let to = (0..self.chips.len()).find(|j| {
                    let b = self.chip_box(cx, *j);
                    let c = mx - off + self.chips[from].w.x / 2.0;
                    *j != from && my > b.y - 2.0 && my < b.bottom() + 2.0 && if *j > from { c > b.mid().0 && c < b.right() } else { c < b.mid().0 && c > b.x }
                });
                if let Some(to) = to {
                    self.move_tab(cx, from, to);
                    self.grab = Grab::Chip { i: to, ox: off, sx: mx, live: true };
                }
            }
        }
    }

    pub fn move_tab(&mut self, cx: &mut Cx, from: usize, to: usize) {
        let sel = cx.cfg.tab;
        let t = cx.cfg.tabs.remove(from);
        cx.cfg.tabs.insert(to, t);
        let c = self.chips.remove(from);
        self.chips.insert(to, c);
        cx.cfg.tab = if sel == from {
            to
        } else if from < sel && sel <= to {
            sel - 1
        } else if to <= sel && sel < from {
            sel + 1
        } else {
            sel
        };
        cx.dirty = true;
    }

    fn reorder(&mut self, cx: &mut Cx, key: &str) {
        let b = self.body(cx);
        if !b.has(self.mx, self.my) {
            return;
        }
        let keys = self.view(cx);
        let (cols, cw, _) = self.grid(cx, keys.len());
        let ch = self.cell(cx).1;
        let (c, l) = (((self.mx - b.x) / cw) as usize, ((self.my - b.y + self.scroll.x) / ch) as usize);
        let to = (l * cols + c.min(cols - 1)).min(keys.len() - 1);
        let Some(now) = keys.iter().position(|k| k == key) else { return };
        if to == now {
            return;
        }
        let there = keys[to].clone();
        let list = if cx.cfg.tabs_on { &mut cx.cfg.tabs[cx.cfg.tab].items } else { &mut cx.cfg.order };
        list.retain(|k| k != key);
        let i = list.iter().position(|k| *k == there).map_or(list.len(), |i| i + (to > now) as usize);
        list.insert(i, key.into());
        cx.dirty = true;
    }

    fn carry(&mut self, cx: &mut Cx, x: f32, y: f32) {
        let (w, h) = (self.w.to, self.h.to);
        (self.x.to, self.y.to) = (x, y);
        let a = self.area();
        let m = cx.cfg.margin;
        cx.cfg.stick = 0;
        let (mut x, mut y) = (x.min(a.right() - 40.0).max(a.x - w + 40.0), y.min(a.bottom() - 40.0).max(a.y - h + 40.0));
        if cx.cfg.edge_snap {
            // pulls in when it gets near an edge, and to the middle along that edge
            let k = 34.0;
            let (l, t, ri, b) = (a.x + m, a.y + m, a.right() - m - w, a.bottom() - m - h);
            if (x - l) < k {
                x = l;
                cx.cfg.stick |= 1
            } else if (ri - x) < k {
                x = ri;
                cx.cfg.stick |= 4
            }
            if (y - t) < k {
                y = t;
                cx.cfg.stick |= 2
            } else if (b - y) < k {
                y = b;
                cx.cfg.stick |= 8
            }
            let (cx0, cy0) = (a.x + (a.w - w) / 2.0, a.y + (a.h - h) / 2.0);
            if cx.cfg.stick & 10 != 0 && (x - cx0).abs() < 18.0 {
                x = cx0
            }
            if cx.cfg.stick & 5 != 0 && (y - cy0).abs() < 18.0 {
                y = cy0
            }
        }
        (self.x.to, self.y.to) = (x, y);
    }

    fn stretch(&mut self, cx: &mut Cx, e: u8, f: R, dx: f32, dy: f32) {
        let (cw, ch) = self.cell(cx);
        let p = self.pads(cx);
        let a = self.area();
        let w = if e & 1 != 0 {
            f.w - dx
        } else if e & 4 != 0 {
            f.w + dx
        } else {
            f.w
        };
        let h = if e & 2 != 0 {
            f.h - dy
        } else if e & 8 != 0 {
            f.h + dy
        } else {
            f.h
        };
        let snap = cx.cfg.size_snap;
        let (hi_w, hi_h) = (if e & 1 != 0 { f.right() - a.x } else { a.right() - f.x }, if e & 2 != 0 { f.bottom() - a.y } else { a.bottom() - f.y });
        if e & 5 != 0 {
            let k = (w - 2.0 * p) / cw;
            let hi = (hi_w - 2.0 * p) / cw;
            cx.cfg.cols = if snap { k.round().min(hi.floor()) } else { k.min(hi) }.max(1.0);
        }
        let top = self.outer(cx, cx.cfg.cols, 1.0).2;
        if e & 10 != 0 {
            let k = (h - 2.0 * p - top) / ch;
            let hi = (hi_h - 2.0 * p - top) / ch;
            cx.cfg.rows = if snap { k.round().min(hi.floor()) } else { k.min(hi) }.max(1.0);
        }
        let (w, h, top) = self.outer(cx, cx.cfg.cols, cx.cfg.rows);
        self.w.to = w;
        self.h.to = h;
        self.top.to = top;
        self.x.to = if e & 1 != 0 { f.right() - w } else { f.x };
        self.y.to = if e & 2 != 0 { f.bottom() - h } else { f.y };
    }

    pub fn down(&mut self, cx: &mut Cx, l: isize, dbl: bool) {
        self.mouse(cx, l);
        if self.intro.is_some() {
            return;
        }
        let (mx, my) = (self.mx, self.my);
        // a click inside the field moves the caret, anywhere else ends the renaming
        if self.edit.is_some() {
            let on = match &self.edit.as_ref().unwrap().0 {
                What::Title => self.hot == Hit::Title,
                What::Chip(i) => self.hot == Hit::Chip(*i),
                What::Item(_) => self.tip_box().has(mx, my),
            };
            if on {
                let e = &mut self.edit.as_mut().unwrap().1;
                if dbl {
                    e.all()
                } else {
                    e.press(mx, &cx.g)
                }
                unsafe { SetCapture(self.surf.h) };
                return;
            }
            self.finish(cx, true);
        }
        self.opened = false;
        let free = !cx.cfg.locked;
        let hand = Grab::Move { ox: mx - self.x.to, oy: my - self.y.to };
        self.grab = match self.hot.clone() {
            Hit::Out => return,
            Hit::Edge(edge) => Grab::Size { edge, from: self.goal(), mx, my },
            _ if held(VK_MENU.0) && free => hand,
            Hit::Title if dbl => return self.start(cx, What::Title),
            Hit::Chip(i) if dbl => return self.start(cx, What::Chip(i)),
            Hit::Chip(i) => {
                let ox = mx - self.chip_box(cx, i).x;
                self.go(cx, i);
                Grab::Chip { i, ox, sx: mx, live: false }
            }
            Hit::Item(key) => {
                let b = self.body(cx);
                let it = self.its.get_mut(&key).unwrap();
                it.press.to = 1.0;
                if dbl && !cx.cfg.single {
                    self.opened = true;
                    desk::open(key.clone(), false);
                }
                // the second click of a double click must not open it twice
                self.opened |= dbl;
                Grab::Item { ox: mx - b.x - it.x.x, oy: my - b.y + self.scroll.x - it.y.x, key, sx: mx, sy: my, live: false }
            }
            _ if free => hand,
            _ => return,
        };
        unsafe { SetCapture(self.surf.h) };
    }

    pub fn up(&mut self, cx: &mut Cx) {
        if let Some((_, e)) = &mut self.edit {
            e.lift();
        }
        let g = std::mem::replace(&mut self.grab, Grab::No);
        for it in self.its.values_mut() {
            it.press.to = 0.0;
        }
        match g {
            Grab::Item { key, live, .. } => {
                if live {
                    if let Hit::Chip(i) = self.at(cx, self.mx, self.my) {
                        self.to_tab(cx, &key, i);
                    }
                } else if cx.cfg.single && !self.opened {
                    desk::open(key, false);
                }
            }
            Grab::Move { .. } => {
                self.rescale();
                let q = self.goal();
                (self.x.to, self.y.to) = if cx.cfg.stick == 0 { self.fit(q.x, q.y, q.w, q.h) } else { (q.x, q.y) };
                self.keep(cx);
            }
            Grab::Size { .. } => self.keep(cx),
            _ => {}
        }
        unsafe {
            let _ = ReleaseCapture();
        }
        self.point(cx);
    }

    pub fn wheel(&mut self, cx: &mut Cx, d: f32) {
        if matches!(self.hot, Hit::Chip(_)) {
            let (i, n) = (cx.cfg.tab as isize - d.signum() as isize, cx.cfg.tabs.len() as isize);
            self.go(cx, i.clamp(0, n - 1) as usize);
            return;
        }
        let m = self.slack(cx);
        self.scroll.to = (self.scroll.to - d * self.cell(cx).1).clamp(0.0, m);
        if m > 0.0 {
            self.bar.x = 1.0;
        }
    }

    // --- context menus

    pub fn menu(&mut self, cx: &mut Cx, l: isize) -> Vec<Entry> {
        self.mouse(cx, l);
        self.finish(cx, true);
        self.tip.to = 0.0;
        let e = Entry::new;
        let mut m = vec![];
        match self.hot.clone() {
            Hit::Out => return m,
            Hit::Item(k) => {
                let sys = k.starts_with("::");
                m.push(e("Open", "\u{E8E5}", Cmd::Open(k.clone(), false)));
                if k.contains("645FF040") {
                    m.push(e("Empty Recycle Bin", "\u{E74D}", Cmd::EmptyBin));
                }
                if !sys {
                    let low = k.to_lowercase();
                    if [".exe", ".lnk", ".bat", ".cmd", ".msi"].iter().any(|x| low.ends_with(x)) {
                        m.push(e("Run as administrator", "\u{E7EF}", Cmd::Open(k.clone(), true)));
                    }
                    m.push(e("Open file location", "\u{E838}", Cmd::Reveal(k.clone())));
                    m.push(Entry::line());
                    m.push(e("Copy path", "\u{E8C8}", Cmd::Copy(k.clone())));
                    m.push(e("Rename", "\u{E8AC}", Cmd::Rename(What::Item(k.clone()))));
                }
                if cx.cfg.tabs_on && cx.cfg.tabs.len() > 1 {
                    let kids = cx.cfg.tabs.iter().enumerate().map(|(i, t)| e(&t.name, "", Cmd::ToTab(k.clone(), i)).tick(i == cx.cfg.tab)).collect();
                    m.push(e("Move to tab", "\u{E8DE}", Cmd::Nothing).kids(kids));
                }
                if !sys {
                    m.push(e("Delete", "\u{E74D}", Cmd::Delete(k.clone())).red());
                    m.push(Entry::line());
                    m.push(e("Properties", "\u{E946}", Cmd::Props(k)));
                }
            }
            Hit::Chip(i) => {
                let n = cx.cfg.tabs.len();
                m.push(e("New tab", "\u{E710}", Cmd::NewTab));
                m.push(e("Rename tab", "\u{E8AC}", Cmd::Rename(What::Chip(i))));
                if i > 0 {
                    m.push(e("Move left", "\u{E76B}", Cmd::MoveTab(i, i - 1)));
                }
                if i + 1 < n {
                    m.push(e("Move right", "\u{E76C}", Cmd::MoveTab(i, i + 1)));
                }
                if n > 1 {
                    m.push(e("Delete tab", "\u{E74D}", Cmd::DelTab(i)).red());
                }
                m.push(Entry::line());
                m.push(e("Hide tabs", "\u{ED1A}", Cmd::Flag(crate::Flag::Tabs)));
            }
            _ => {
                let c = &cx.cfg;
                m.push(e("Task Manager", "\u{E9D9}", Cmd::Tasks));
                m.push(Entry::line());
                m.push(e("New folder", "\u{E8F4}", Cmd::NewFolder));
                m.push(e("New tab", "\u{E710}", Cmd::NewTab));
                m.push(e("Rename dock", "\u{E8AC}", Cmd::Rename(What::Title)));
                m.push(e("Fit to icons", "\u{E9A6}", Cmd::Fit));
                m.push(e("Refresh", "\u{E72C}", Cmd::Refresh));
                m.push(Entry::line());
                let bg = ["Solid", "Acrylic", "Liquid glass"].iter().enumerate().map(|(i, n)| e(n, "", Cmd::Mode(i)).tick(c.mode == i)).collect();
                m.push(e("Background", "\u{E790}", Cmd::Nothing).kids(bg));
                use crate::Flag::*;
                let show = [("Name", Title, c.title_on), ("Tabs", Tabs, c.tabs_on), ("Icon names", Labels, c.labels), ("Lock in place", Lock, c.locked)];
                let show = show.into_iter().map(|(n, f, on)| e(n, "", Cmd::Flag(f)).tick(on)).collect();
                m.push(e("View", "\u{E7B3}", Cmd::Nothing).kids(show));
            }
        }
        m.push(e("Settings", "\u{E713}", Cmd::Settings));
        m
    }

    // --- every frame

    fn tip_box(&self) -> R {
        let w = self.tip_at.2.x;
        r(self.tip_at.0.x - w / 2.0, self.tip_at.1.x, w, 30.0)
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if !self.ready {
            return false;
        }
        let mut mv = false;
        self.intro_step(cx, dt);
        let intro = self.intro;
        if intro.is_none() {
            self.title.to = cx.cfg.title_on as u8 as f32;
            self.tabs.to = cx.cfg.tabs_on as u8 as f32;
            self.place(cx, false);
            self.scroll.to = self.scroll.to.clamp(0.0, self.slack(cx));
        }
        let follow = matches!(self.grab, Grab::Move { .. }) || (matches!(self.grab, Grab::Size { .. }) && !cx.cfg.size_snap);
        match intro {
            Some((_, false)) => {
                mv |= self.x.step(dt, 7.5) | self.y.step(dt, 7.5);
            }
            Some(_) => {
                // position and size share one motion, or the edges would wobble against each other
                for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
                    mv |= s.bounce(dt, 11.5, 0.72);
                }
            }
            _ => {
                let k = if follow { 55.0 } else { 19.0 };
                for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h, &mut self.top] {
                    mv |= s.step(dt, k);
                }
            }
        }
        mv |= intro.is_some();
        mv |= self.title.step(dt, 16.0) | self.tabs.step(dt, 16.0) | self.scroll.step(dt, 20.0) | self.vis.step(dt, 13.0);
        self.bar.to = 0.0;
        if !self.scroll.rest() {
            self.bar.x = 1.0;
        }
        mv |= self.bar.step(dt, 3.0);

        // tabs
        let (rects, _) = self.chip_rects(cx, self.w.to);
        while self.chips.len() < rects.len() {
            let q = rects[self.chips.len()];
            self.chips.push(Chip { x: Sp::at(q.x), y: Sp::at(q.y), w: Sp { x: 0.0, v: 0.0, to: q.w }, hov: Sp::default() });
        }
        self.chips.truncate(rects.len());
        let (hot, d, p) = (self.hot.clone(), self.rect(), self.pads(cx));
        for (i, (c, q)) in self.chips.iter_mut().zip(&rects).enumerate() {
            (c.x.to, c.y.to, c.w.to) = (q.x, q.y, q.w);
            if let Grab::Chip { i: j, ox, live: true, .. } = self.grab {
                if i == j {
                    c.x.x = (self.mx - ox - d.x - p).clamp(4.0, (d.w - 2.0 * p - c.w.x - 4.0).max(4.0));
                    c.x.v = 0.0;
                    mv = true;
                }
            }
            c.hov.to = (hot == Hit::Chip(i)) as u8 as f32;
            mv |= c.x.step(dt, 24.0) | c.y.step(dt, 24.0) | c.w.step(dt, 24.0) | c.hov.step(dt, 26.0);
        }
        if let Some(c) = self.chips.get(cx.cfg.tab) {
            let (x, y, w) = (c.x.x, c.y.x, c.w.x);
            let dragged = matches!(self.grab, Grab::Chip { live: true, .. });
            let q = &mut self.pill;
            (q.0.to, q.1.to, q.2.to) = (x, y, w);
            if q.2.x == 0.0 || dragged {
                (q.0.x, q.1.x, q.2.x) = (x, y, w);
            }
            mv |= q.0.step(dt, 23.0) | q.1.step(dt, 23.0) | q.2.step(dt, 23.0);
        }
        if let Some(s) = &mut self.swap {
            mv = true;
            if !s.t.step(dt, 13.0) {
                self.swap = None;
            }
        }

        // icons
        let b = self.body(cx);
        for (k, it) in self.its.iter_mut() {
            if let Grab::Item { key, ox, oy, live: true, .. } = &self.grab {
                if key == k {
                    (it.x.x, it.y.x) = (self.mx - b.x - ox, self.my - b.y + self.scroll.x - oy);
                    (it.x.v, it.y.v) = (0.0, 0.0);
                    mv = true;
                    continue;
                }
            }
            it.hov.to = (matches!(&hot, Hit::Item(h) if h == k) || self.drop.as_ref() == Some(k)) as u8 as f32;
            mv |= it.x.step(dt, 20.0) | it.y.step(dt, 20.0) | it.hov.step(dt, 24.0) | it.press.bounce(dt, 34.0, 0.6);
            mv |= if intro.is_some() { it.a.bounce(dt, 17.0, 0.62) } else { it.a.step(dt, 15.0) };
        }
        self.its.retain(|_, i| !i.gone || i.a.x > 0.01);

        // the name of an icon, or the field to rename it
        let over = match (&self.edit, &hot) {
            (Some((What::Item(k), e)), _) => Some((k.clone(), e.text(), true)),
            (None, Hit::Item(k)) if cx.cfg.tips && !cx.cfg.labels && matches!(self.grab, Grab::No) => self.its.get(k).map(|i| (k.clone(), i.name.clone(), false)),
            _ => None,
        };
        self.hot_t += dt;
        let mut show = false;
        if let Some((k, t, ed)) = over {
            if ed || self.hot_t > 0.35 || self.tip.x > 0.3 {
                let it = &self.its[&k];
                let w = (cx.g.width(&t, 13.0, 400) + 24.0).clamp(if ed { 120.0 } else { 0.0 }, 320.0);
                let half = cx.cfg.icon / 2.0 + 10.0;
                let (x, mid) = (b.x + it.x.to, b.y + it.y.to - self.scroll.to);
                let a = self.area();
                let y = if mid - half - 34.0 > a.y { mid - half - 32.0 } else { mid + half + 2.0 };
                let q = &mut self.tip_at;
                (q.0.to, q.1.to, q.2.to) = (x.min(a.right() - w / 2.0 - 4.0).max(a.x + w / 2.0 + 4.0), y, w);
                if self.tip.x < 0.05 {
                    (q.0.x, q.1.x, q.2.x) = (q.0.to, q.1.to + 6.0, w);
                }
                self.tip_text = t;
                show = true;
            } else {
                mv = true;
            }
        }
        self.tip.to = show as u8 as f32;
        mv |= self.tip.step(dt, 20.0) | self.tip_at.0.step(dt, 24.0) | self.tip_at.1.step(dt, 24.0) | self.tip_at.2.step(dt, 24.0);
        mv |= self.edit.is_some();

        self.region(mv);
        self.paint(cx, dt);
        if self.vis.to == 0.0 && self.vis.rest() {
            unsafe {
                let _ = ShowWindow(self.surf.h, SW_HIDE);
            }
        }
        mv
    }

    // the window covers the whole desktop, but only this part of it is there for the mouse
    fn region(&mut self, mv: bool) {
        let mut a = self.rect().grow(if mv { SHADOW } else { 8.0 });
        if self.tip.x > 0.01 || self.tip.to > 0.0 {
            a = a.join(&self.tip_box().grow(if mv { SHADOW } else { 2.0 }));
        }
        let (o, wide) = self.rgn;
        let ok = if mv { wide && o.x <= a.x && o.y <= a.y && o.right() >= a.right() && o.bottom() >= a.bottom() } else { !wide && o == a };
        if ok {
            return;
        }
        // some room to move in, so it isn't set again for each frame
        let a = if mv { a.join(&self.goal()).grow(120.0) } else { a };
        self.rgn = (a, mv);
        let s = self.s;
        unsafe {
            let g = CreateRectRgn((a.x * s).floor() as i32, (a.y * s).floor() as i32, (a.right() * s).ceil() as i32, (a.bottom() * s).ceil() as i32);
            SetWindowRgn(self.surf.h, Some(g), false);
        }
    }

    fn icon(&self, cx: &mut Cx, k: &str, b: R, dx: f32, op: f32, p: &Pal, lifted: bool) {
        let Some(it) = self.its.get(k) else { return };
        let (n, lab) = (cx.cfg.icon, cx.cfg.labels);
        let a = it.a.x.clamp(0.0, 1.0) * op;
        if a < 0.01 {
            return;
        }
        let ch = self.cell(cx).1;
        let (x, y) = (b.x + it.x.x + dx, b.y + it.y.x - self.scroll.x);
        if y + ch / 2.0 < b.y - 2.0 && !lifted || y - ch / 2.0 > b.bottom() + 2.0 && !lifted {
            return;
        }
        let iy = if lab { y - LABEL / 2.0 } else { y };
        let g = &cx.g;
        let h = it.hov.x;
        if h > 0.01 && !lifted {
            let (hw, hh) = (n / 2.0 + 7.0, n / 2.0 + 7.0);
            let q = r(x - hw, iy - hh, hw * 2.0, hh * 2.0 + if lab { LABEL } else { 0.0 });
            let q = if lab { r(x - hw.max(38.0), q.y, hw.max(38.0) * 2.0, q.h) } else { q };
            g.fill(q.grow((h - 1.0) * 4.0), (cx.cfg.radius - cx.cfg.pad).clamp(6.0, 16.0), alpha(p.hover, h * a));
        }
        let k1 = (0.55 + 0.45 * it.a.x) * (1.0 + 0.05 * h - 0.1 * it.press.x) * if lifted { 1.1 } else { 1.0 };
        let s = self.s;
        let z = n * k1;
        let (mut ix, mut iy0, mut z2) = (x - z / 2.0, iy - z / 2.0, z);
        if (k1 - 1.0).abs() < 0.001 {
            // on whole pixels it stays sharp
            (ix, iy0, z2) = ((ix * s).round() / s, (iy0 * s).round() / s, (z * s).round() / s);
        }
        if let Some(pic) = cx.icon(k, (n * s).round() as u32) {
            cx.g.bmp(&pic, r(ix, iy0, z2, z2), a);
        }
        if lab {
            let w = self.cell(cx).0.max(76.0) - 6.0;
            let renaming = matches!(&self.edit, Some((What::Item(e), _)) if e == k);
            if !renaming {
                cx.g.text(&it.name, r(x - w / 2.0, iy + n / 2.0 + 3.0, w, LABEL), 12.0, 400, alpha(p.text, a), Al::M);
            }
        }
    }

    fn paint(&mut self, cx: &mut Cx, dt: f32) {
        let s = self.s;
        let g = cx.g.clone();
        if self.surf.begin(&g, s).is_err() {
            return;
        }
        let v = self.vis.x.clamp(0.0, 1.0);
        let c = cx.cfg.clone();
        let p = pal(&c, cx.wall.as_ref().map_or(0.2, |w| w.lum), 0.0);
        let d = self.rect();
        // while it comes in it's a round piece, and its corners settle as it opens
        let round = if self.intro.is_some() { mix(d.w.min(d.h) / 2.0, c.radius, ((d.w.min(d.h) - c.icon) / 90.0).clamp(0.0, 1.0)) } else { c.radius };
        let back = cx.wall.as_ref().map(|w| (w, 0.0, 0.0));
        let gone = r(d.x + d.w * (1.0 - v) * 0.03, d.y + (1.0 - v) * 14.0, d.w * (1.0 - (1.0 - v) * 0.06), d.h);
        g.glass(&self.surf, gone, round, c.mode, c.look(), 0.0, back, v, c.shadow);

        let mut edit = self.edit.take();
        let body = self.body(cx);
        let lift = match &self.grab {
            Grab::Item { key, live: true, .. } => Some(key.clone()),
            _ => None,
        };
        let surf = &self.surf;
        surf.pen(&g, || {
            g.xf(0.0, (1.0 - v) * 14.0, 1.0, 0.0, 0.0);
            // the pieces above and below the grid stay clear of the icons that scroll by
            g.clip(r(d.x, body.y - if self.scroll.x > 0.5 { 0.0 } else { 6.0 }, d.w, body.h + if self.slack(cx) > self.scroll.x + 0.5 { 0.0 } else { 8.0 }));
            let keys = self.view(cx);
            let mut dx = 0.0;
            let mut op = v;
            if let Some(w) = &self.swap {
                let t = w.t.x;
                for k in &w.old {
                    self.icon(cx, k, body, -w.dir * t * body.w * 0.55, v * (1.0 - t * 1.6).max(0.0), &p, false);
                }
                dx = w.dir * (1.0 - t) * body.w * 0.55;
                op = v * t;
            }
            for k in keys.iter().filter(|k| Some(*k) != lift.as_ref()) {
                self.icon(cx, k, body, dx, op, &p, false);
            }
            for k in self.its.iter().filter(|i| i.1.gone).map(|i| i.0.clone()).collect::<Vec<_>>() {
                self.icon(cx, &k, body, 0.0, v, &p, false);
            }
            if keys.is_empty() && self.intro.is_none() && self.swap.is_none() {
                g.text("Drop something here", body, 13.0, 400, alpha(p.faint, v), Al::M);
            }
            let m = self.slack(cx);
            if m > 0.0 && self.bar.x > 0.01 {
                let k = (body.h * body.h / (body.h + m)).max(24.0);
                let y = body.y + (body.h - k) * (self.scroll.x / m).clamp(0.0, 1.0);
                g.fill(r(d.right() - 7.0, y, 3.0, k), 2.0, alpha(p.faint, self.bar.x.min(1.0) * v));
            }
            g.unclip();

            if self.title.x > 0.01 {
                let k = self.title.x * v;
                let q = self.title_box(cx);
                match &mut edit {
                    Some((What::Title, e)) => e.draw(&g, q, Al::M, &p, dt),
                    _ => g.text(&c.title, r(q.x, q.y - (1.0 - self.title.x) * 8.0, q.w, q.h), 14.0, 600, alpha(p.text, k), Al::M),
                }
            }
            if self.tabs.x > 0.01 && !self.chips.is_empty() {
                let k = self.tabs.x * v;
                let q0 = self.chip_box(cx, 0);
                let (bx, by) = (q0.x - self.chips[0].x.x, q0.y - self.chips[0].y.x);
                let pill = r(bx + self.pill.0.x, by + self.pill.1.x, self.pill.2.x, CHIP);
                g.fill(pill, 9.0, alpha(if c.acc_on { p.acc } else { p.sel }, k));
                for i in 0..self.chips.len() {
                    let q = self.chip_box(cx, i);
                    let h = self.chips[i].hov.x;
                    g.fill(q, 9.0, alpha(p.hover, h * k * if i == c.tab { 0.0 } else { 1.0 }));
                    // how much of the pill is over this tab decides the colour of its text
                    let on = ((q.right().min(pill.right()) - q.x.max(pill.x)) / q.w.max(1.0)).clamp(0.0, 1.0) * (1.0 - ((pill.y - q.y).abs() / CHIP).min(1.0));
                    let to = if c.acc_on { p.on_acc } else { p.text };
                    let t = [0, 1, 2, 3].map(|j| mix(p.sub[j], to[j], on));
                    let q = r(q.x + 8.0, q.y, q.w - 16.0, q.h);
                    match &mut edit {
                        Some((What::Chip(j), e)) if *j == i => e.draw(&g, q, Al::M, &Pal { text: t, acc: t, ..p }, dt),
                        _ => g.text(&c.tabs[i].name, q, 13.0, 600, alpha(t, k), Al::M),
                    }
                }
            }
        });

        let a = self.tip.x * v;
        if a > 0.01 {
            let q = self.tip_box();
            let back = cx.wall.as_ref().map(|w| (w, 0.0, 0.0));
            g.glass(surf, q, 9.0, c.mode, c.look(), 0.62, back, a, 0.22);
            let p = pal(&c, cx.wall.as_ref().map_or(0.2, |w| w.lum), 0.62);
            surf.pen(&g, || {
                let q = r(q.x + 11.0, q.y, q.w - 22.0, q.h);
                match &mut edit {
                    Some((What::Item(_), e)) => e.draw(&g, q, Al::M, &p, dt),
                    _ => g.text(&self.tip_text, q, 13.0, 400, alpha(p.text, a), Al::M),
                }
            });
        }
        if let Some(k) = lift {
            surf.pen(&g, || self.icon(cx, &k, body, 0.0, 0.95, &p, true));
        }
        self.edit = edit;
        surf.show();
    }

    // which icon is at a point of the screen, for things dragged in from elsewhere
    pub fn under(&self, cx: &Cx, x: i32, y: i32) -> Option<String> {
        match self.at(cx, (x - self.org.0) as f32 / self.s, (y - self.org.1) as f32 / self.s) {
            Hit::Item(k) => Some(k),
            _ => None,
        }
    }
}
