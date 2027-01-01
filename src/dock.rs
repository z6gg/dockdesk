use crate::anim::*;
use crate::cfg::{gid, Group, Look, Tab};
use crate::desk;
use crate::fall::Fall;
use crate::gfx::*;
use crate::menu::Entry;
use crate::ui::*;
use crate::{Cmd, Cx};
use std::collections::{HashMap, HashSet};
use windows::core::Result;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const CHIP: f32 = 28.0;
const LABEL: f32 = 18.0;
// an open group: the strip with its name, and the space around its icons
const NAME: f32 = 36.0;
const EDGE: f32 = 10.0;

// how a dock's name sits: on the background, on nothing, or on a piece of its own
const FULL: usize = 0;
const BUMP: usize = 2;

// how a minidock sits: anywhere, hanging from an edge of the screen like a drop, or as an island near one
const FLOAT: usize = 0;
const EXT: usize = 1;
const ISLE: usize = 2;
pub const MINIS: [&str; 3] = ["Floating", "Extension", "Island"];
pub const MINI_MIN: f32 = 28.0;
pub const MINI_MAX: f32 = 128.0;
// how long and how high an island can be
pub const ISLE_W: (f32, f32) = (40.0, 800.0);
pub const ISLE_H: (f32, f32) = (20.0, 200.0);
// how far it's open runs up to this instead of 1, so it comes to rest without a last little jump
const WIDE: f32 = 1000.0;
// the same for an extension, and its curves
pub const EXT_W: (f32, f32) = (20.0, 600.0);
pub const EXT_H: (f32, f32) = (20.0, 300.0);
pub const CURVE: (f32, f32) = (0.0, 120.0);
// how far it opens before it leaves the edge
const STAY: f32 = 0.45;
// how much bigger the curves of an open one are
const GROWN: f32 = 1.7;

#[derive(Default)]
struct It {
    name: String,
    x: Sp,
    y: Sp,
    // there (1) or not (0), also its size while it appears
    a: Sp,
    // turned by the fall, and how far it's into its place in a group
    rot: Sp,
    join: Sp,
    // left out by the search
    hide: Sp,
    hov: Sp,
    // selected
    sel: Sp,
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
    Find,
    Empty,
    // in an open group
    Kid(String),
    Name,
    Panel,
    // the button of a minidock, and its edges
    Mini,
    Rim(u8),
    // one of the small icons on it, when they can be clicked
    Small(String),
}

enum Grab {
    No,
    Move { ox: f32, oy: f32 },
    Size { edge: u8, from: R, mx: f32, my: f32 },
    Item { key: String, ox: f32, oy: f32, sx: f32, sy: f32, live: bool },
    Chip { i: usize, ox: f32, sx: f32, live: bool },
    Tile { ox: f32, oy: f32, sx: f32, sy: f32, live: bool },
    Grow { edge: u8, size: f32, at: (f32, f32), sx: f32, sy: f32 },
}

// where the button of a minidock belongs, the edge that's nearest, and the screen around it
#[derive(Clone, Copy, Default)]
struct Nook {
    q: R,
    edge: usize,
    a: R,
}

#[derive(Clone, PartialEq)]
pub enum What {
    Title,
    Chip(usize),
    Item(String),
    Group(String),
    Find,
}

// where a dragged icon would go: between others, or onto one
#[derive(Default)]
struct Aim {
    to: usize,
    onto: Option<String>,
    t: f32,
    ready: bool,
    live: bool,
}

// a group that's open, its icons fly from the small ones to their places
struct Open {
    key: String,
    t: Sp,
    side: Sp,
}

// how the dock comes in
#[derive(Clone, Copy)]
struct Intro {
    kind: usize,
    t: f32,
    open: bool,
}

pub const INTROS: [&str; 6] = ["Liquid", "Fade In", "Slide In", "Unfold", "Pop Up", "Rain"];

struct Swap {
    old: Vec<String>,
    dir: f32,
    t: Sp,
}

#[derive(Default)]
struct Shake {
    at: [f32; 2],
    dir: [f32; 2],
    turns: [Vec<std::time::Instant>; 2],
}

impl Shake {
    // true when it's been going back and forth hard: wide strokes, along the same line, one right after the other
    fn add(&mut self, x: f32, y: f32) -> bool {
        for (i, v) in [x, y].into_iter().enumerate() {
            let d = v - self.at[i];
            if self.dir[i] == 0.0 || d * self.dir[i] > 0.0 {
                self.at[i] = v;
                if self.dir[i] == 0.0 {
                    self.dir[i] = d.signum() * (d != 0.0) as u8 as f32;
                }
            } else if d.abs() > 110.0 {
                (self.at[i], self.dir[i]) = (v, d.signum());
                self.turns[i].push(std::time::Instant::now());
            }
            self.turns[i].retain(|t| t.elapsed().as_secs_f32() < 1.4 * crate::slow());
        }
        self.turns.iter().any(|t| t.len() >= 8)
    }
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
    // how much the name has a line of its own above, is beside the tabs, or below the icons, and the height it takes there
    above: Sp,
    row: Sp,
    under: Sp,
    base: Sp,
    // how far the name is out of the background, and how wide it is there
    out: Sp,
    name_w: Sp,
    name_x: Sp,
    // the space beside the name, towards the icons and the other way
    air: [Sp; 2],
    tabs: Sp,
    scroll: Sp,
    // it scrolls sideways
    side: bool,
    // the search bar below the icons: its height now, and all of it
    foot: Sp,
    foot_h: f32,
    finding: bool,
    query: String,
    // what's still written in it while it closes
    asked: String,
    pick: usize,
    left: Vec<String>,
    chosen: Option<String>,
    // where the dock was before the bar made room for itself, and how long the mouse has been away
    below: Option<f32>,
    away: f32,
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
    tip_was: String,
    tip_mix: Sp,
    mx: f32,
    my: f32,
    opened: bool,
    rgn: (R, bool),
    intro: Option<Intro>,
    small: f32,
    aim: Aim,
    open: Option<Open>,
    fall: Option<Fall>,
    // on the way back after a fall
    home: f32,
    shake: Shake,
    // the tabs that only show while the mouse is at the top
    peek: bool,
    peek_t: f32,
    low: bool,
    ink: Ink,
    // the same for each text in it, for an open group and for the tooltip
    // the same for a name without a background, only the wallpaper is behind it
    sun: Sp,
    group_ink: Ink,
    tip_ink: Ink,
    pub on: bool,
    pub drop: Option<String>,
    pub ready: bool,
    // something is being dragged over it
    pub lured: bool,
    // it just opened and belongs above the other docks
    pub raise: bool,
    // selected on the desktop, and how much of that shows
    pub picked: bool,
    mark: Sp,
    // the minidock: how far it's open, its button, how much that is a pill or has a strip, and what the mouse does with it
    mini: bool,
    wide: Sp,
    tile: [Sp; 4],
    nook: Nook,
    isle: Sp,
    brim: Sp,
    // how big an island's icons are when it has room for them
    unit_isle: f32,
    // 0 with 2 by 2 icons on the button, 1 with 3 by 3
    grid: Sp,
    glow: Sp,
    push: Sp,
    // since it was opened, until it opens or closes by itself, and of its entrance
    since: f32,
    wait: f32,
    soon: f32,
    shade: bool,
    track: bool,
    // how much an open one hangs from the edge of the screen like its button, and how many icons a row on that has room for
    root: Sp,
    most: usize,
    // selected icons, whether that's going on in any dock, and what says how many: there or not, in the corner or outside
    pub sel: HashSet<String>,
    mode: Sp,
    count: Sp,
    outside: Sp,
    said: String,
    // this press selects instead of opening, and where it was
    tap: bool,
    from: (f32, f32),
}

// an extension of a size: its width, its height, its corners, and how wide and deep its curves are
pub fn ext(z: f32) -> [f32; 5] {
    [0.8, 0.94, 0.34, 0.42, 0.36].map(|k| (z * k).round())
}
fn blend(a: R, b: R, k: f32) -> R {
    r(mix(a.x, b.x, k), mix(a.y, b.y, k), mix(a.w, b.w, k), mix(a.h, b.h, k))
}
// the square in it that the icons are in
fn inner(b: R, side: bool) -> f32 {
    let (long, deep) = if side { (b.h, b.w) } else { (b.w, b.h) };
    (long * 0.8).min(deep * 0.68)
}
// how long an island is for that many icons of a size
pub fn isle(z: f32, n: f32) -> f32 {
    (z * (n * 0.72 + 0.44)).max(z * 1.6)
}
fn seen_group(cx: &Cx, seen: &HashSet<String>, key: &str) -> bool {
    cx.cfg.d.group(key).is_some_and(|g| g.items.iter().any(|k| seen.contains(k)))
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
    monitor(px, py, false)
}

pub fn monitor(px: f32, py: f32, all: bool) -> RECT {
    unsafe {
        let m = MonitorFromPoint(POINT { x: px as i32, y: py as i32 }, MONITOR_DEFAULTTONEAREST);
        let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        if all {
            i.rcMonitor
        } else {
            i.rcWork
        }
    }
}

// the nearest edge of an area, and as far along it as something that big can be; which edges those are
pub fn nearest(a: R, m: f32, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, u8) {
    let (l, t) = (a.x + m, a.y + m);
    let (e, b) = ((a.right() - m - w).max(l), (a.bottom() - m - h).max(t));
    let far = [x - l, y - t, e - x, b - y];
    let i = (0..4).min_by(|i, j| far[*i].total_cmp(&far[*j])).unwrap();
    let (x, y) = match i {
        0 => (l, y.clamp(t, b)),
        1 => (x.clamp(l, e), t),
        2 => (e, y.clamp(t, b)),
        _ => (x.clamp(l, e), b),
    };
    let mut k = 1 << i;
    if i % 2 == 1 {
        k |= if x <= l { 1 } else { (x >= e) as u8 * 4 };
    } else {
        k |= if y <= t { 2 } else { (y >= b) as u8 * 8 };
    }
    (x, y, k)
}

// how big the squares of the grid are
pub fn square(a: R, n: f32) -> f32 {
    a.w / ((n / 2.0).round().max(1.0) * 2.0)
}
// the nearest place on the grid: with either side on a line, or with its middle on one. The lines are counted from the middle
// of the screen, so there's always one through that, and the outermost ones keep the distance from the edge
pub fn align(a: R, n: f32, m: f32, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
    let z = square(a, n);
    let one = |p: f32, len: f32, lo: f32, all: f32| {
        let mid = lo + all / 2.0;
        let line = |v: f32| mid + ((v - mid) / z).round() * z;
        let (c, e) = (line(p + len / 2.0), (line(p + len)).min(lo + all - m) - len);
        // the middle of the screen pulls harder
        let pull = if (c - mid).abs() < 0.5 { 0.5 } else { 1.0 };
        let l = [(line(p).max(lo + m), 1.0), (e, 1.0), (c - len / 2.0, pull)];
        l.into_iter().min_by(|i, j| ((i.0 - p).abs() * i.1).total_cmp(&((j.0 - p).abs() * j.1))).unwrap().0
    };
    (one(x, w, a.x, a.w), one(y, h, a.y, a.h))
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
            above: z,
            row: z,
            under: z,
            base: z,
            out: Sp::at((cx.cfg.name_back != FULL) as u8 as f32),
            name_w: z,
            name_x: Sp::at(cx.cfg.name_x),
            air: [Sp::at(cx.cfg.name_near), Sp::at(cx.cfg.name_edge)],
            tabs: z,
            scroll: z,
            side: false,
            foot: z,
            foot_h: 40.0,
            finding: false,
            query: String::new(),
            asked: String::new(),
            pick: 0,
            left: vec![],
            chosen: None,
            below: None,
            away: 0.0,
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
            tip_was: String::new(),
            tip_mix: Sp::at(1.0),
            mx: -1.0,
            my: -1.0,
            opened: false,
            rgn: (R::default(), false),
            intro: None,
            small: 0.0,
            aim: Aim::default(),
            open: None,
            fall: None,
            home: 0.0,
            shake: Shake::default(),
            peek: false,
            peek_t: 0.0,
            low: false,
            ink: Ink::default(),
            sun: Sp::at(cx.wall.as_ref().is_some_and(|w| w.lum > 0.5) as u8 as f32),
            group_ink: Ink::default(),
            tip_ink: Ink::default(),
            on: true,
            drop: None,
            ready: false,
            lured: false,
            raise: false,
            picked: false,
            mark: z,
            mini: false,
            wide: Sp::at(WIDE),
            tile: [z; 4],
            nook: Nook::default(),
            isle: z,
            brim: z,
            unit_isle: 0.0,
            grid: z,
            glow: z,
            push: z,
            since: 9.0,
            wait: 0.0,
            soon: 0.0,
            shade: true,
            track: false,
            root: z,
            most: 4,
            sel: HashSet::new(),
            mode: z,
            count: z,
            outside: z,
            said: String::new(),
            tap: false,
            from: (0.0, 0.0),
        })
    }

    // its settings are the ones from before or after something was changed
    pub fn recall(&mut self, cx: &mut Cx) {
        self.grab = Grab::No;
        // it doesn't grow for icons that come back
        let rows = cx.cfg.d.rows;
        self.sync(cx);
        cx.cfg.d.rows = rows;
        let d = &mut cx.cfg.d;
        let (at, size, turned) = (d.mini_at, d.mini_size, d.mini && !self.mini);
        d.back = d.pos;
        self.settle(cx);
        if turned {
            // it has a place already
            (cx.cfg.d.mini_at, cx.cfg.d.mini_size) = (at, size);
        }
        self.rescale();
        self.settle(cx);
        self.on = true;
    }
    // is any of it in there, in pixels of the screen
    pub fn touches(&self, cx: &Cx, a: RECT) -> bool {
        let q = self.shape(cx);
        let ((x, y), (e, b)) = (self.to_px(q.x, q.y), self.to_px(q.right(), q.bottom()));
        self.vis.to > 0.5 && (a.left as f32) < e && a.right as f32 > x && (a.top as f32) < b && a.bottom as f32 > y
    }

    // --- selecting icons

    // the selected ones, in the order they're in
    pub fn chosen(&self, cx: &Cx) -> Vec<String> {
        let d = &cx.cfg.d;
        // a group that's selected brings its icons along
        let kids = d.groups.iter().filter(|g| !self.sel.contains(&format!("group:{}", g.id))).flat_map(|g| &g.items);
        d.tabs.iter().flat_map(|t| &t.items).chain(kids).filter(|k| self.sel.contains(*k)).cloned().collect()
    }
    pub fn any(&self) -> bool {
        !self.sel.is_empty()
    }
    pub fn has(&self, k: &str) -> bool {
        self.sel.contains(k)
    }
    pub fn unselect(&mut self) {
        self.on |= self.any();
        self.sel.clear();
    }
    fn pick(&mut self, k: &str) {
        if !self.sel.remove(k) {
            self.sel.insert(k.into());
        }
    }
    // is the mouse on one of them
    pub fn chose(&self) -> bool {
        matches!(&self.hot, Hit::Item(k) | Hit::Kid(k) if self.sel.contains(k))
    }
    // a rectangle around icons, in pixels of the screen, and what was selected before
    pub fn lasso(&mut self, cx: &Cx, a: RECT, had: &HashSet<String>) {
        let mut l = had.clone();
        if !self.tucked() && self.vis.to > 0.5 && self.fall.is_none() && self.intro.is_none() {
            let (q, b, o, n) = (self.dips(a), self.body(cx), self.off(self.scroll.x), self.unit(cx) / 2.0);
            let hit = |x: f32, y: f32| q.x < x + n && q.right() > x - n && q.y < y + n && q.bottom() > y - n;
            let open = self.open.as_ref().filter(|o| o.t.to > 0.5).map(|o| (self.panel(cx, &o.key).0, self.kids(cx, &o.key)));
            for k in self.view(cx) {
                let i = &self.its[&k];
                let (x, y) = (b.x + i.x.to - o.0, b.y + i.y.to - o.1);
                if hit(x, y) && b.grow(4.0).has(x, y) && !open.as_ref().is_some_and(|p| p.0.has(x, y)) {
                    l.insert(k);
                }
            }
            for (p, k) in open.iter().flat_map(|(p, l)| l.iter().map(move |k| (p, k))) {
                let i = &self.its[k];
                if hit(p.x + i.x.to, p.y + i.y.to) {
                    l.insert(k.clone());
                }
            }
        }
        if l != self.sel {
            (self.sel, self.on) = (l, true);
        }
    }
    // where it says how many: in the corner, or outside where a name without a background would be, only below; and is the corner free
    fn tally(&self, cx: &Cx) -> (R, R, bool) {
        let (d, b, all) = (self.plate(cx), self.body(cx), self.rect());
        let (w, h) = (cx.g.width(&self.said, 11.5, 600).ceil() + 8.0, 18.0);
        let e = self.pads(cx).max(cx.cfg.radius * 0.35).max(6.0);
        let q = r(d.right() - e - w, d.bottom() - h - 5.0, w, h);
        let (o, half, lab) = (self.off(self.scroll.to), self.unit(cx) / 2.0 + 6.0, cx.cfg.labels());
        let wide = if lab { half.max(40.0) } else { half };
        let over = |k: &String| {
            let i = &self.its[k];
            let (x, y) = (b.x + i.x.to - o.0, b.y + i.y.to - o.1);
            x - wide < q.right() && x + wide > q.x && y + half + if lab { LABEL / 2.0 } else { 0.0 } > q.y && y - half < q.bottom()
        };
        let free = self.foot.to + self.base.to == 0.0 && self.slack(cx) < 1.0 && q.x > d.x + e && !self.view(cx).iter().any(over);
        let (side, a) = (self.inset(cx).min(d.w * 0.3), self.area());
        let x = d.x + side + (d.w - 2.0 * side - w) * self.name_x.x;
        let y = if d.bottom() + 4.0 + h < a.bottom() { d.bottom() + 4.0 } else { all.y - h - 4.0 };
        (q, r(x, y, w, h), free)
    }
    // others that are selected too follow the one that was let go
    fn gather_to(&mut self, cx: &mut Cx, key: &str, l: Vec<String>) {
        let mut at = key.to_string();
        for k in l {
            self.free(cx, &k);
            cx.cfg.d.beside(&k, &at, true);
            at = k;
        }
        cx.dirty = true;
        cx.out.push(Cmd::Sync);
    }
    fn free(&mut self, cx: &mut Cx, k: &str) {
        if cx.cfg.d.home(k).is_some() {
            self.eject(cx, k);
        }
    }
    // the first of them becomes a group with the others
    pub fn bunch(&mut self, cx: &mut Cx, l: &[String]) {
        for k in &l[1..] {
            let into = cx.cfg.d.home(&l[0]).unwrap_or(l[0].clone());
            self.merge(cx, k, &into);
        }
    }

    // is it being moved, and is it in the middle of the screen
    pub fn roams(&self) -> bool {
        matches!(self.grab, Grab::Tile { live: true, .. }) || matches!(self.grab, Grab::Move { .. }) && (self.mx - self.from.0).hypot(self.my - self.from.1) > 4.0
    }
    pub fn centered(&self) -> [bool; 2] {
        let (g, a) = (self.aimed().mid(), self.area().mid());
        [(g.0 - a.0).abs() < 1.0, (g.1 - a.1).abs() < 1.0]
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
        if c.labels() {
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
        self.dips(work(x, y))
    }
    // the screen it's on, with what the taskbar covers
    fn whole(&self) -> R {
        let (x, y) = self.mid();
        let mut a = self.dips(monitor(x, y, true));
        a.h = a.h.min(self.surf.ht as f32 / self.s - a.y);
        a
    }
    fn dips(&self, a: RECT) -> R {
        let s = self.s;
        r((a.left - self.org.0) as f32 / s, (a.top - self.org.1) as f32 / s, (a.right - a.left) as f32 / s, (a.bottom - a.top) as f32 / s)
    }
    // to the nearest pixel: what comes to rest there is sharp and doesn't have to jump the last bit
    fn px(&self, v: f32) -> f32 {
        (v * self.s).round() / self.s
    }
    // --- the dock's name

    // what's behind it; one that hangs from the edge of the screen is a single piece
    fn back(&self, cx: &Cx) -> usize {
        match cx.cfg.name_back {
            _ if self.low_name(cx) || self.in_row(cx, self.w.to) => FULL,
            b if self.rooted(cx) && (b == BUMP || self.nook.edge == 1) => FULL,
            b => b,
        }
    }

    // the height it takes
    fn cap(&self, cx: &Cx) -> f32 {
        self.px(cx.cfg.name_size + cx.cfg.name_near + cx.cfg.name_edge)
    }
    // and while that changes
    fn cap_now(&self, cx: &Cx) -> f32 {
        let v = cx.cfg.name_size + self.air[0].x + self.air[1].x;
        if self.air.iter().all(|a| a.rest()) {
            self.px(v)
        } else {
            v
        }
    }
    fn name_wide(&self, cx: &Cx) -> f32 {
        cx.g.width(&self.title_text(cx), cx.cfg.name_size, 600).min(420.0) + 24.0
    }
    // outside the background it stays clear of the round corners
    fn inset(&self, cx: &Cx) -> f32 {
        cx.cfg.radius.max(8.0) * 0.8 + if self.back(cx) == BUMP { 8.0 } else { 0.0 }
    }
    // the part of the dock that has a background
    fn plate(&self, cx: &Cx) -> R {
        let d = self.rect();
        let up = (self.cap_now(cx) * self.title.x * self.out.x).clamp(0.0, d.h - 1.0);
        r(d.x, d.y + up, d.w, d.h - up)
    }
    // below the icons, when it opens down from the top edge of the screen
    fn low_name(&self, cx: &Cx) -> bool {
        let d = &cx.cfg.d;
        cx.cfg.name_low && d.title_on && self.mini && d.mini_mode != FLOAT && self.nook.edge == 1
    }
    // beside the tabs, as long as there's room for both in a dock that wide
    fn in_row(&self, cx: &Cx, w: f32) -> bool {
        let d = &cx.cfg.d;
        if !cx.cfg.name_row || !d.title_on || !d.tabs_on || self.low_name(cx) {
            return false;
        }
        let all: f32 = (0..d.tabs.len()).map(|i| self.chip_wide(cx, i) + 4.0).sum();
        all + self.name_wide(cx) + 4.0 <= w - 2.0 * self.pads(cx)
    }
    fn row_box(&self, cx: &Cx) -> R {
        let (d, p, w, h) = (self.rect(), self.pads(cx), self.name_wide(cx), cx.cfg.name_size + 18.0);
        r(d.right() - p - w, d.y + p + self.air[1].x - 3.0 + (self.chip(cx) - h) / 2.0, w, h)
    }
    fn title_box(&self, cx: &Cx) -> R {
        blend(self.line_box(cx), self.row_box(cx), self.row.x)
    }
    fn line_box(&self, cx: &Cx) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        let y = mix(d.y + p * (1.0 - self.out.x), d.bottom() - p - self.cap_now(cx), self.under.x);
        if self.back(cx) == FULL {
            return r(d.x + p + 8.0, y, d.w - 2.0 * p - 16.0, self.cap_now(cx));
        }
        let e = self.inset(cx).min(d.w * 0.3);
        let w = self.name_w.x.min(d.w - 2.0 * e).max(1.0);
        r(d.x + (d.w - w) * self.name_x.x, y, w, self.cap_now(cx))
    }
    // the part of that the letters are in: on the full background they can be anywhere along the top
    fn title_spot(&self, cx: &Cx) -> R {
        let mut q = self.line_box(cx);
        // the letters are in the middle only when both spaces are the same
        q.y += (self.air[1].x - self.air[0].x) / 2.0 * (1.0 - 2.0 * self.under.x);
        if self.back(cx) != FULL {
            return q.grow(-6.0);
        }
        let all = q.w + 24.0;
        let w = (cx.g.width(&self.title_text(cx), cx.cfg.name_size, 600) + 24.0).min(all);
        blend(r(q.x - 12.0 + (all - w) * self.name_x.x, q.y, w, q.h), self.row_box(cx), self.row.x)
    }

    fn tabs_there(&self, cx: &Cx) -> bool {
        cx.cfg.d.tabs_on && (!cx.cfg.d.tabs_hide || self.peek)
    }
    fn title_text(&self, cx: &Cx) -> String {
        match &self.edit {
            Some((What::Title, e)) => e.text(),
            _ => cx.cfg.d.title.clone(),
        }
    }
    fn chip_text(&self, cx: &Cx, i: usize) -> String {
        match &self.edit {
            Some((What::Chip(j), e)) if *j == i => e.text(),
            _ => cx.cfg.d.tabs[i].name.clone(),
        }
    }

    // how big a tab is
    fn chip(&self, cx: &Cx) -> f32 {
        self.px(CHIP * cx.cfg.tab_k)
    }
    fn chip_wide(&self, cx: &Cx, i: usize) -> f32 {
        let k = cx.cfg.tab_k;
        (cx.g.width(&self.chip_text(cx, i), 13.0 * k, 600) + 24.0 * k).clamp(40.0 * k, 190.0 * k)
    }

    // the tabs under the name: as many beside each other as fit, but never fewer than two
    fn chip_rects(&self, cx: &Cx, w: f32) -> (Vec<R>, f32) {
        let gap = 4.0;
        let room = w - 2.0 * self.pads(cx) - 8.0;
        let ws: Vec<f32> = (0..cx.cfg.d.tabs.len()).map(|i| self.chip_wide(cx, i).min(room)).collect();
        let tall = self.chip(cx);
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
                out.push(r(x, y, k, tall));
                x += k + gap;
            }
            y += tall + gap;
            i += n;
        }
        (out, y - gap)
    }

    fn base_for(&self, cx: &Cx) -> f32 {
        if self.low_name(cx) {
            self.cap(cx)
        } else {
            0.0
        }
    }
    // where the name goes now
    fn aim_name(&mut self, cx: &Cx, jump: bool) {
        let (on, row, low) = (cx.cfg.d.title_on, self.in_row(cx, self.w.to), self.low_name(cx));
        (self.above.to, self.row.to, self.under.to) = ((on && !row && !low) as u8 as f32, row as u8 as f32, low as u8 as f32);
        // one that isn't there yet doesn't come from the other place
        if jump || self.title.x < 0.01 {
            self.row.set(self.row.to);
            self.under.set(self.under.to);
        }
        if jump {
            self.above.set(self.above.to);
        }
    }

    // whole size and the height above the icons, for a number of columns and rows
    fn outer(&self, cx: &Cx, cols: f32, rows: f32) -> (f32, f32, f32) {
        let c = &cx.cfg;
        let (cw, ch) = self.cell(cx);
        let p = self.pads(cx);
        let mut w = 2.0 * p + cols * cw;
        if c.d.title_on {
            w = w.max(self.name_wide(cx) + 2.0 * p.max(if self.back(cx) == FULL { 0.0 } else { self.inset(cx) }));
        }
        if c.d.tabs_on {
            w = w.max(150.0);
        }
        let mut top = 0.0;
        let (row, base) = (self.in_row(cx, w), self.base_for(cx));
        let above = c.d.title_on && !row && base == 0.0;
        if above {
            top += self.cap(cx);
        }
        // beside the tabs the same space goes around both
        if row {
            top += c.name_near + c.name_edge - 18.0;
        }
        if self.tabs_there(cx) {
            top += self.chip_rects(cx, w).1 + 8.0 + if above { 0.0 } else { 4.0 };
        } else if row {
            // the tabs that hide come back beside it, nothing has to move for them
            top += self.chip(cx) + 12.0;
        }
        (self.px(w), self.px(2.0 * p + top + rows * ch + self.foot.to + base), self.px(top))
    }

    pub fn rect(&self) -> R {
        r(self.x.x, self.y.x, self.w.x.max(1.0), self.h.x.max(1.0))
    }
    fn goal(&self) -> R {
        r(self.x.to, self.y.to, self.w.to, self.h.to)
    }

    fn fit(&self, x: f32, y: f32, w: f32, h: f32) -> (f32, f32) {
        let a = self.whole();
        (self.px(x.min(a.right() - w).max(a.x)), self.px(y.min(a.bottom() - h).max(a.y)))
    }

    fn count(&self, cx: &Cx) -> usize {
        let d = &cx.cfg.d;
        let n = |l: &Vec<String>| l.iter().filter(|k| self.there(cx, k)).count();
        let all = d.tabs.iter().map(|t| n(&t.items));
        if d.tabs_on {
            all.max().unwrap_or(0)
        } else {
            all.sum()
        }
    }
    // just as many rows as the icons need
    fn refit(&self, cx: &mut Cx) {
        if cx.cfg.d.fit {
            let n = self.count(cx).max(1);
            let rows = n.div_ceil((cx.cfg.d.cols + 0.02).max(1.0) as usize);
            if (cx.cfg.d.rows + 0.02) as usize != rows {
                cx.cfg.d.rows = rows as f32;
            }
        }
    }

    // new goals after anything changed its size; edges it's stuck to stay where they are
    pub fn settle(&mut self, cx: &mut Cx) {
        if cx.cfg.d.cols <= 0.0 || matches!(self.grab, Grab::Size { .. }) {
            return;
        }
        self.turned(cx);
        self.refit(cx);
        if let Some((x, y)) = cx.cfg.d.back.take() {
            (self.x.to, self.y.to) = ((x - self.org.0 as f32) / self.s, (y - self.org.1 as f32) / self.s);
        }
        let (a, z) = (self.area(), self.whole());
        let (cw, ch) = self.cell(cx);
        // a big icon size can ask for more than the screen has
        cx.cfg.d.cols = cx.cfg.d.cols.min((z.w - 2.0 * self.pads(cx)) / cw).max(1.0);
        let top = self.outer(cx, cx.cfg.d.cols, 1.0).2;
        cx.cfg.d.rows = cx.cfg.d.rows.min((z.h - 2.0 * self.pads(cx) - top - self.foot.to - self.base_for(cx)) / ch).max(1.0);
        let (w, h, top) = self.outer(cx, cx.cfg.d.cols, cx.cfg.d.rows);
        let (o, k, m) = (self.goal(), cx.cfg.d.stick, cx.cfg.margin);
        // with the tabs out it still grows from the edge it grew from
        if !self.peek && self.below.is_none() {
            self.low = o.mid().1 > a.mid().1;
        }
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
        } else if let Some(y) = self.below {
            // the search opens downwards, and afterwards it's back where it was
            y
        } else if self.low {
            o.bottom() - h
        } else {
            o.y
        };
        let (mut x, mut y) = self.fit(x, y, w, h);
        if cx.cfg.edge_snap {
            if k == 0 {
                (x, y, cx.cfg.d.stick) = self.edge(cx, x, y, w, h);
            }
            x = x.min(a.right() - m - w).max(a.x + m);
            y = y.min(a.bottom() - m - h).max(a.y + m);
            (x, y) = (self.px(x), self.px(y));
        }
        if self.mini && cx.cfg.d.mini_mode != FLOAT {
            (x, y) = self.berth(cx, w, h);
            cx.cfg.d.stick = 0;
        }
        if self.intro.is_some() {
            return;
        }
        (self.x.to, self.y.to, self.w.to, self.h.to, self.top.to, self.base.to) = (x, y, w, h, top, self.base_for(cx));
        if self.finding {
            return;
        }
        self.below = None;
        self.keep(cx);
    }

    fn keep(&mut self, cx: &mut Cx) {
        let mut y = self.y.to;
        if self.peek && self.low {
            // the place it has without them
            self.peek = false;
            y += self.h.to - self.outer(cx, cx.cfg.d.cols, cx.cfg.d.rows).1;
            self.peek = true;
        }
        cx.cfg.d.pos = Some((self.x.to * self.s + self.org.0 as f32, y * self.s + self.org.1 as f32));
        cx.dirty = true;
    }

    fn rescale(&mut self) {
        let (x, y) = self.mid();
        let n = dpi(x, y);
        if n != self.s {
            let k = self.s / n;
            let [tx, ty, ..] = &mut self.tile;
            for v in [&mut self.x, &mut self.y, tx, ty] {
                v.x *= k;
                v.to *= k;
            }
            self.s = n;
        }
    }

    // --- the minidock: one button that opens into the dock and closes again

    // how far it's open, 0 to 1
    fn t(&self) -> f32 {
        (self.wide.x / WIDE).clamp(0.0, 1.0)
    }
    fn tucked(&self) -> bool {
        self.mini && self.wide.to < WIDE / 2.0
    }
    pub fn spread(&self) -> bool {
        self.mini && !self.tucked()
    }
    fn to_px(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.s + self.org.0 as f32, y * self.s + self.org.1 as f32)
    }
    fn tile_size(&self, cx: &Cx) -> f32 {
        let d = &cx.cfg.d;
        if d.mini_size > 0.0 { d.mini_size } else { cx.cfg.icon }.clamp(MINI_MIN, MINI_MAX)
    }

    fn ext(&self, cx: &Cx) -> [f32; 5] {
        let d = &cx.cfg.d;
        let [w, h, k, x, y] = ext(self.tile_size(cx));
        [if d.ext_w > 0.0 { d.ext_w } else { w }, if d.ext_h > 0.0 { d.ext_h } else { h }, d.ext_round.unwrap_or(k), d.ext_curve.unwrap_or(x), d.ext_deep.unwrap_or(y)]
    }

    // does it hang from the edge when it's open too
    fn rooted(&self, cx: &Cx) -> bool {
        cx.cfg.ext_open && self.mini && cx.cfg.d.mini_mode == EXT
    }
    // how much of that there is right now: none once it's pulled off
    fn grip(&self, cx: &Cx) -> f32 {
        let (p, a) = (self.plate(cx), self.nook.a);
        let far = [p.x - a.x, p.y - a.y, a.right() - p.right(), a.bottom() - p.bottom()][self.nook.edge].abs();
        self.root.x.clamp(0.0, 1.0) * self.brim.x.clamp(0.0, 1.0) * (1.0 - far / 40.0).clamp(0.0, 1.0)
    }
    // is the button as long as the dock
    fn same(&self, cx: &Cx) -> bool {
        cx.cfg.mini_match && cx.cfg.d.mini_mode != FLOAT
    }
    // how many icons fit in a row on it then
    fn room(&self, cx: &Cx) -> usize {
        let q = self.nook.q;
        let u = self.unit_isle.min(q.w.min(q.h) / 0.72).max(1.0);
        if self.same(cx) {
            ((q.w.max(q.h) / u - 0.2) / 0.72).floor().clamp(1.0, 12.0) as usize
        } else {
            4
        }
    }

    // the nearest edge is found again each time, so it's right on any screen
    fn find_nook(&self, cx: &Cx) -> Nook {
        let (c, d) = (&cx.cfg, &cx.cfg.d);
        let (px, py) = d.mini_at.unwrap_or(self.mid());
        let a = self.dips(work(px, py));
        let (x, y) = ((px - self.org.0 as f32) / self.s, (py - self.org.1 as f32) / self.s);
        let far = [x - a.x, y - a.y, a.right() - x, a.bottom() - y];
        let edge = (0..4).min_by(|i, j| far[*i].total_cmp(&far[*j])).unwrap();
        let (z, side) = (self.tile_size(cx), edge % 2 == 0);
        let snap = if c.edge_snap { c.margin } else { 0.0 };
        // how long it is, how far from the edge, and from the corners
        let (long, m, end) = match d.mini_mode {
            EXT => (self.ext(cx)[0], 0.0, self.ext(cx)[3] + 4.0),
            ISLE => {
                let n = self.view(cx).len().clamp(1, 4) as f32;
                let (w, h) = (isle(z, n), if side { a.h } else { a.w } - 16.0);
                (if d.isle_w > 0.0 { d.isle_w } else { w }.min(h), 8.0, 8.0)
            }
            _ => (z, snap, snap),
        };
        let z = match d.mini_mode {
            EXT => self.ext(cx)[1],
            ISLE if d.isle_h > 0.0 => d.isle_h,
            _ => z,
        };
        // as long as the dock, as far as that still looks like a button; how deep it is stays its own
        let long = if self.same(cx) { if side { self.h.to } else { self.w.to }.min(if side { a.h } else { a.w } * 0.6).max(long) } else { long };
        let (long, z) = (self.px(long), self.px(z));
        let (w, h, mx, my) = if side { (z, long, m, end) } else { (long, z, end, m) };
        let (lo, hi) = ((a.x + mx, a.y + my), (a.right() - mx - w, a.bottom() - my - h));
        let (mut x, mut y) = ((x - w / 2.0).min(hi.0).max(lo.0), (y - h / 2.0).min(hi.1).max(lo.1));
        if d.mini_mode != FLOAT || c.edge_snap {
            match edge {
                0 => x = lo.0,
                1 => y = lo.1,
                2 => x = hi.0,
                _ => y = hi.1,
            }
        }
        Nook { q: r(self.px(x), self.px(y), w, h), edge, a }
    }
    fn tile_box(&self) -> R {
        let [x, y, w, h] = self.tile.map(|s| s.x);
        r(x, y, w.max(1.0), h.max(1.0))
    }
    // a little larger under the mouse, smaller while it's pressed
    fn button(&self) -> R {
        self.tile_box().grow((self.glow.x * 1.5 - self.push.x * 2.5) * (1.0 - self.t()))
    }
    // the background there is right now, on its way between the button and the dock
    fn shape(&self, cx: &Cx) -> R {
        let (t, p) = (self.t(), self.plate(cx));
        let g = self.grip(cx);
        if t >= 1.0 && g <= 0.001 {
            return p;
        }
        let (b, k) = (self.button(), self.brim.x.clamp(0.0, 1.0));
        let mut c = b.blend(&p, t);
        if k > 0.0 {
            // an extension goes on behind the edge, so its corners there aren't seen until it leaves,
            // and that's when its curves are gone
            let n = (1.0 - self.loose() / 60.0).max(0.0) * (mix(self.ext(cx)[2], cx.cfg.radius, t) + 6.0);
            let o = ((t - STAY) / (1.0 - STAY)).clamp(0.0, 1.0);
            let o = o * o * (3.0 - 2.0 * o) * (1.0 - g);
            let side = |was: f32, b: f32, p: f32| mix(was, mix(b, p, o), k);
            let (e, f) = (c.right(), c.bottom());
            match self.nook.edge {
                0 => (c.x, c.w) = (side(c.x, b.x - n, p.x), e - side(c.x, b.x - n, p.x)),
                1 => (c.y, c.h) = (side(c.y, b.y - n, p.y), f - side(c.y, b.y - n, p.y)),
                2 => c.w = side(e, b.right() + n, p.right()) - c.x,
                _ => c.h = side(f, b.bottom() + n, p.bottom()) - c.y,
            }
        }
        c
    }
    // how far the button is from the edge it belongs to
    fn loose(&self) -> f32 {
        let (q, b) = (self.nook.q, self.tile_box());
        if self.nook.edge % 2 == 0 {
            (b.x - q.x).abs()
        } else {
            (b.y - q.y).abs()
        }
    }
    // the square its small icons are in: further from the edge in an extension, with room around them
    fn seat(&self) -> R {
        let (b, k) = (self.button(), self.brim.x.clamp(0.0, 1.0));
        let side = self.nook.edge % 2 == 0;
        let (long, deep) = if side { (b.h, b.w) } else { (b.w, b.h) };
        let (z, o) = (inner(b, side), deep / 2.0 - (long / 2.0).min(deep / 2.0));
        let (x, y) = b.mid();
        let (x, y) = match self.nook.edge {
            0 => (x + o, y),
            1 => (x, y + o),
            2 => (x - o, y),
            _ => (x, y - o),
        };
        // icons in a row have all of it
        b.blend(&r(x - z / 2.0, y - z / 2.0, z, z), k * (1.0 - self.isle.x.clamp(0.0, 1.0)))
    }
    // where it's going
    fn aimed(&self) -> R {
        if self.tucked() {
            self.nook.q
        } else {
            self.goal()
        }
    }
    // the button and what's between it and the edge of the screen
    fn reach(&self, cx: &Cx) -> R {
        let Nook { q, edge, a } = self.nook;
        let more = if cx.cfg.d.mini_mode == EXT { self.ext(cx)[3] * 0.4 } else { 0.0 };
        match edge {
            _ if cx.cfg.d.mini_mode == FLOAT => q,
            0 => r(a.x, q.y - more, q.right() - a.x, q.h + 2.0 * more),
            1 => r(q.x - more, a.y, q.w + 2.0 * more, q.bottom() - a.y),
            2 => r(q.x, q.y - more, a.right() - q.x, q.h + 2.0 * more),
            _ => r(q.x - more, q.y, q.w + 2.0 * more, a.bottom() - q.y),
        }
    }
    // is a point on the open dock, or where its button was
    fn near(&self, cx: &Cx, x: f32, y: f32) -> bool {
        let group = self.open.as_ref().is_some_and(|o| self.panel(cx, &o.key).0.has(x, y));
        group || self.reach(cx).join(&self.rect()).has(x, y)
    }
    // 3 by 3 once each of them is big enough to tell what it is
    fn dense(&self, cx: &Cx) -> f32 {
        let q = self.nook.q;
        let side = if cx.cfg.d.mini_mode == EXT { inner(q, self.nook.edge % 2 == 0) } else { q.w.min(q.h) };
        match cx.cfg.d.mini_grid {
            0 => (side >= 66.0) as u8 as f32,
            n => (n - 1) as f32,
        }
    }
    // where a small icon is in the button: its middle, its size, and whether it shows
    fn perch(&self, b: R, i: usize, n: usize) -> (f32, f32, f32, f32) {
        let z = b.w.min(b.h);
        let (x, y) = b.mid();
        let ((x2, y2, m2), (x3, y3, m3), f) = (self.slot(i.min(3), n.min(4), z), self.slot(i.min(8), n, z), self.grid.x.clamp(0.0, 1.0));
        let (dx, dy, m) = (mix(x2, x3, f), mix(y2, y3, f), mix(m2, m3, f));
        // in a row on an island, along whichever way that's long
        let k = n.clamp(1, self.most);
        let q = self.nook.q;
        // as big as they'd be anyway, unless the island is too small for that
        let u = self.unit_isle.min(q.w.min(q.h) / 0.72).min(q.w.max(q.h) / (k as f32 * 0.72 + 0.2)) * z / q.w.min(q.h).max(1.0);
        // on a long one they move apart a bit
        let gap = if self.most == 4 { 0.72 } else { (q.w.max(q.h) * 0.88 / k as f32 / self.unit_isle.max(1.0)).clamp(0.72, 1.1) };
        let o = (i.min(k - 1) as f32 - (k - 1) as f32 / 2.0) * u * gap;
        let more = (q.w - q.h).abs();
        let (kx, ky) = if more < 12.0 {
            let side = self.nook.edge % 2 == 0;
            (!side as u8 as f32, side as u8 as f32)
        } else {
            (((b.w - z) / more).min(1.0), ((b.h - z) / more).min(1.0))
        };
        let p = self.isle.x.clamp(0.0, 1.0);
        let on = |v: bool| v as u8 as f32;
        (x + mix(dx, o * kx, p), y + mix(dy, o * ky, p), mix(m, u * 0.56, p), mix(if i < 4 { 1.0 } else { on(i < 9) * f }, on(i < self.most), p))
    }

    // where the dock opens at an edge
    fn berth(&self, cx: &Cx, w: f32, h: f32) -> (f32, f32) {
        let Nook { q, edge, a } = self.find_nook(cx);
        let m = cx.cfg.margin;
        // one that hangs there is right at the edge, with room for its curves beside it
        let (z, m) = if self.rooted(cx) { (0.0, m.max(self.ext(cx)[3] * GROWN)) } else { (m, m) };
        let (mx, my) = if edge % 2 == 0 { (z, m) } else { (m, z) };
        let (l, t, e, b) = (a.x + mx, a.y + my, a.right() - mx - w, a.bottom() - my - h);
        let (x, y) = q.mid();
        // the search opens downwards
        let (x, y) = (x - w / 2.0, self.below.unwrap_or(y - h / 2.0));
        let (x, y) = match edge {
            0 => (l, y),
            1 => (x, t),
            2 => (e, y),
            _ => (x, b),
        };
        (self.px(x.min(e).max(l)), self.px(y.min(b).max(t)))
    }
    // the closed dock goes along with its button
    fn follow(&mut self, cx: &mut Cx) {
        let Nook { q, a, .. } = self.find_nook(cx);
        let ((x, y), w, h) = (q.mid(), self.w.to, self.h.to);
        self.x.set(self.px((x - w / 2.0).min(a.right() - w).max(a.x)));
        self.y.set(self.px((y - h / 2.0).min(a.bottom() - h).max(a.y)));
        cx.cfg.d.stick = 0;
    }
    // the button goes to an edge of the screen, beside the dock; the nearest one when none is given
    fn moor(&mut self, cx: &mut Cx, edge: Option<usize>) {
        let (g, a) = (self.goal(), self.area());
        let far = [g.x - a.x, g.y - a.y, a.right() - g.right(), a.bottom() - g.bottom()];
        let (x, y) = g.mid();
        let (x, y) = match edge.unwrap_or_else(|| (0..4).min_by(|i, j| far[*i].total_cmp(&far[*j])).unwrap()) {
            0 => (a.x + 1.0, y),
            1 => (x, a.y + 1.0),
            2 => (a.right() - 2.0, y),
            _ => (x, a.bottom() - 2.0),
        };
        cx.cfg.d.mini_at = Some(self.to_px(x, y));
    }
    // it stays somewhere inside the open dock
    fn tether(&self, cx: &mut Cx) {
        let Some((x, y)) = cx.cfg.d.mini_at else { return };
        let (g, z) = (self.goal(), self.tile_size(cx) / 2.0);
        let (l, t) = self.to_px(g.x + z, g.y + z);
        let (e, b) = self.to_px(g.right() - z, g.bottom() - z);
        cx.cfg.d.mini_at = Some((x.min(e).max(l), y.min(b).max(t)));
    }

    // it was made a minidock, or a normal one again
    fn turned(&mut self, cx: &mut Cx) {
        if self.mini == cx.cfg.d.mini {
            return;
        }
        self.mini = cx.cfg.d.mini;
        if !self.mini {
            self.wide.to = WIDE;
            return;
        }
        cx.cfg.d.mini_size = self.tile_size(cx);
        cx.cfg.d.mini_at = Some(self.mid());
        if cx.cfg.d.mini_mode != FLOAT {
            self.moor(cx, None);
        }
        self.fix_tile(cx);
        self.furl(cx);
    }
    fn fix_tile(&mut self, cx: &Cx) {
        self.nook = self.find_nook(cx);
        self.unit_isle = self.tile_size(cx);
        let q = self.nook.q;
        self.tile = [q.x, q.y, q.w, q.h].map(Sp::at);
        self.most = self.room(cx);
        self.isle.set((cx.cfg.d.mini_mode == ISLE || self.same(cx)) as u8 as f32);
        self.root.set(self.rooted(cx) as u8 as f32);
        self.brim.set((cx.cfg.d.mini_mode == EXT) as u8 as f32);
        self.grid.set(self.dense(cx));
    }
    fn widen(&mut self, cx: &mut Cx) {
        if self.tucked() {
            // a screen may have gone away since, and taken only one of the two along
            let (x, y) = self.nook.q.mid();
            if cx.cfg.d.mini_mode == FLOAT && !self.goal().has(x, y) {
                self.follow(cx);
                self.settle(cx);
            }
            (self.wide.to, self.raise) = (WIDE, true);
            (self.since, self.wait, self.tip.to, self.on) = (0.0, 0.0, 0.0, true);
            self.point(cx);
        }
    }
    fn furl(&mut self, cx: &mut Cx) {
        self.finish(cx, true);
        self.fold();
        self.gather(cx);
        (self.scroll.to, self.wide.to, self.wait, self.tip.to) = (0.0, 0.0, 0.0, 0.0);
        (self.hot, self.on) = (Hit::Out, true);
    }
    // a click somewhere on the screen
    pub fn aside(&mut self, cx: &mut Cx, p: POINT) {
        let (x, y) = ((p.x - self.org.0) as f32 / self.s, (p.y - self.org.1) as f32 / self.s);
        if self.spread() && matches!(self.grab, Grab::No) && !cx.picking && !self.near(cx, x, y) {
            self.furl(cx);
        }
    }
    // opens and closes by itself; true while it's about to
    fn tend(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if !self.mini {
            return false;
        }
        self.since += dt;
        let shut = self.tucked();
        let inside = if shut { matches!(self.hot, Hit::Mini | Hit::Rim(_) | Hit::Small(_)) } else { self.near(cx, self.mx, self.my) };
        // while icons are being selected an open one stays that way
        let idle = matches!(self.grab, Grab::No) && self.edit.is_none() && !cx.busy && (shut || !cx.picking);
        let want = if self.lured { shut } else { cx.cfg.hover() && idle && shut == inside };
        if !want {
            self.wait = 0.0;
            return false;
        }
        self.wait += dt;
        let c = &cx.cfg;
        let most = match shut {
            false => c.mini_late,
            _ if self.lured => 0.35,
            _ => c.mini_soon,
        };
        // the rest of the app's animations have a speed of their own, waiting is in real seconds
        if self.wait > most * c.speed.clamp(0.2, 4.0) {
            if shut {
                self.widen(cx);
            } else {
                self.furl(cx);
            }
        }
        true
    }
    fn stow(&mut self, cx: &Cx, dt: f32) -> bool {
        let mut mv = self.wide.step(dt, if self.wide.to > 0.0 { 15.0 * cx.cfg.mini_in } else { 18.0 * cx.cfg.mini_out });
        self.root.to = self.rooted(cx) as u8 as f32;
        mv |= self.root.step(dt, 19.0);
        if !self.mini {
            return mv;
        }
        self.nook = self.find_nook(cx);
        self.unit_isle = self.tile_size(cx);
        let q = self.nook.q;
        self.soon = (self.soon - dt).max(0.0);
        let k = match self.grab {
            Grab::Tile { live: true, .. } if cx.cfg.grid_on => 34.0,
            Grab::Tile { live: true, .. } | Grab::Grow { .. } => 60.0,
            _ if self.soon > 0.0 => 9.0,
            _ => 19.0,
        };
        let gone = self.wide.rest() && self.wide.to > 0.0;
        for (v, to) in self.tile.iter_mut().zip([q.x, q.y, q.w, q.h]) {
            v.to = to;
            if gone {
                v.set(to);
            }
            mv |= v.step(dt, k);
        }
        self.most = self.room(cx);
        self.isle.to = (cx.cfg.d.mini_mode == ISLE || self.same(cx)) as u8 as f32;
        self.brim.to = (cx.cfg.d.mini_mode == EXT) as u8 as f32;
        self.grid.to = self.dense(cx);
        self.glow.to = matches!(self.hot, Hit::Mini | Hit::Rim(_) | Hit::Small(_)) as u8 as f32;
        self.push.to = matches!(self.grab, Grab::Tile { live: false, .. }) as u8 as f32;
        mv | self.isle.step(dt, 19.0) | self.brim.step(dt, 19.0) | self.grid.step(dt, 19.0) | self.glow.step(dt, 26.0) | self.push.step(dt, 34.0)
    }
    // where an extension runs into the edge; the curves go into the dock's sides as those move out, or while it's pulled off
    fn hang(&self, cx: &Cx) -> Option<[f32; 4]> {
        let (Nook { edge, a, .. }, [_, h, _, x, y]) = (self.nook, self.ext(cx));
        let (t, g, p) = (self.t(), self.grip(cx), self.plate(cx));
        let more = mix(1.0, GROWN, t * g);
        let (x, y) = (x * more, (y * more).min(mix(h, if edge % 2 == 0 { p.w } else { p.h } * 0.7, t * g)));
        let k = self.brim.x.clamp(0.0, 1.0) * (1.0 - t / STAY).max(g) * (1.0 - self.loose() / 40.0).max(0.0);
        let at = [a.x, a.y, a.right(), a.bottom()][edge];
        (x * k > 0.5 && y * k > 0.5).then_some([at, edge as f32, x * k, y * k])
    }
    // what's behind the edge isn't drawn; once it's off the edge its shadow has room again
    fn hidden(&self, cx: &Cx, cur: &R) -> Option<R> {
        let (Nook { edge, a, .. }, t) = (self.nook, self.t());
        let off = [cur.x - a.x, cur.y - a.y, a.right() - cur.right(), a.bottom() - cur.bottom()][edge];
        let more = if off > 0.0 { off * 4.0 + ((t - 0.8) * 5.0).max(0.0) * SHADOW } else { 0.0 };
        ((t < 1.0 || self.grip(cx) > 0.001) && self.brim.x > 0.002).then(|| a.grow(more))
    }

    // an icon that's there, or a group with any that are
    fn there(&self, cx: &Cx, k: &str) -> bool {
        let live = |k: &str| self.its.get(k).is_some_and(|i| !i.gone);
        match cx.cfg.d.group(k) {
            Some(g) => g.items.iter().any(|k| live(k)),
            _ => live(k),
        }
    }
    fn view(&self, cx: &Cx) -> Vec<String> {
        let d = &cx.cfg.d;
        if !self.query.is_empty() {
            // out of every tab and group; names that begin with it come first
            let name = |k: &String| self.its[k].name.to_lowercase();
            let on = |k: &&String| self.its.get(*k).is_some_and(|i| !i.gone) && self.query.split_whitespace().all(|w| name(k).contains(w));
            let mut l: Vec<String> = d.all().filter(on).cloned().collect();
            l.sort_by_key(|k| !name(k).starts_with(&self.query));
            return l;
        }
        let tabs = if d.tabs_on { &d.tabs[d.tab..d.tab + 1] } else { &d.tabs[..] };
        tabs.iter().flat_map(|t| &t.items).filter(|k| self.there(cx, k)).cloned().collect()
    }
    fn kids(&self, cx: &Cx, key: &str) -> Vec<String> {
        cx.cfg.d.group(key).map_or(vec![], |g| g.items.iter().filter(|k| self.its.get(*k).is_some_and(|i| !i.gone)).cloned().collect())
    }

    // columns, rows, a cell's size, and how long all of it is the way it scrolls
    fn grid(&self, cx: &Cx, n: usize) -> (usize, usize, f32, f32, f32) {
        let (cw, ch) = self.cell(cx);
        let room = (self.w.to - 2.0 * self.pads(cx)).max(1.0);
        let cols = ((room / cw + 0.02).floor() as usize).max(1);
        let (rows, cw) = (((cx.cfg.d.rows + 0.02) as usize).max(1), room / cols as f32);
        // what's left over is shared out between the rows
        let ch = ((self.h.to - 2.0 * self.pads(cx) - self.top.to - self.foot.to - self.base.to) / rows as f32).max(ch);
        if self.side {
            // what doesn't fit goes on beside it, a page at a time, so nothing moves to another place
            let (full, rest) = (n / (cols * rows), n % (cols * rows));
            return (cols, rows, cw, ch, (full * cols + rest.min(cols)) as f32 * cw);
        }
        (cols, rows, cw, ch, n.div_ceil(cols) as f32 * ch)
    }
    // column and row of an icon
    fn spot(&self, i: usize, cols: usize, rows: usize) -> (usize, usize) {
        if self.side {
            let (page, i) = (i / (cols * rows), i % (cols * rows));
            (page * cols + i % cols, i / cols)
        } else {
            (i % cols, i / cols)
        }
    }
    // icons fade as they go past the ends instead of being cut off there
    fn seen(&self, x: f32, y: f32, b: R, n: f32) -> f32 {
        let (at, len) = if self.side { (x, b.w) } else { (y, b.h) };
        (((at + n).min(len + n - at) / (2.0 * n)).clamp(0.0, 1.0) * 1.15).min(1.0).powi(2)
    }
    fn off(&self, v: f32) -> (f32, f32) {
        if self.side {
            (v, 0.0)
        } else {
            (0.0, v)
        }
    }
    fn body(&self, cx: &Cx) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        r(d.x + p, d.y + p + self.top.x, (d.w - 2.0 * p).max(0.0), (d.h - 2.0 * p - self.top.x - self.foot.x - self.base.x).max(0.0))
    }
    fn slack(&self, cx: &Cx) -> f32 {
        let need = self.grid(cx, self.view(cx).len()).4;
        let p = 2.0 * self.pads(cx);
        (need - if self.side { self.w.to - p } else { self.h.to - p - self.top.to - self.foot.to - self.base.to }).max(0.0)
    }

    fn place(&mut self, cx: &Cx, jump: bool) {
        let side = cx.cfg.side || cx.cfg.side_one && cx.cfg.d.rows < 1.98;
        if side != self.side {
            self.side = side;
            self.scroll.set(0.0);
        }
        let keys = self.view(cx);
        let (cols, rows, cw, ch, _) = self.grid(cx, keys.len());
        // whole pixels on the screen, seen from where the dock is going
        let (g, p, n) = (self.goal(), self.pads(cx), self.unit(cx) / 2.0);
        let (bx, by) = (g.x + p, g.y + p + self.top.to);
        for (i, k) in keys.iter().enumerate() {
            let (c, l) = self.spot(i, cols, rows);
            let x = self.px(bx + c as f32 * cw + cw / 2.0 - n) + n - bx;
            let y = self.px(by + l as f32 * ch + ch / 2.0 - n) + n - by;
            let Some(it) = self.its.get_mut(k) else {
                continue;
            };
            (it.x.to, it.y.to) = (x, y);
            if jump || !it.put {
                it.x.set(x);
                it.y.set(y);
                it.put = true;
            }
        }
        if let Some(o) = &self.open {
            let key = o.key.clone();
            let kids = self.kids(cx, &key);
            let (a, cols) = self.panel(cx, &key);
            let (cw, ch) = self.cell(cx);
            for (i, k) in kids.iter().enumerate() {
                let x = self.px(a.x + EDGE + (i % cols) as f32 * cw + cw / 2.0 - n) + n - a.x;
                let y = self.px(a.y + NAME + EDGE + (i / cols) as f32 * ch + ch / 2.0 - n) + n - a.y;
                let it = self.its.get_mut(k).unwrap();
                (it.x.to, it.y.to) = (x, y);
                if !it.put {
                    it.x.set(x);
                    it.y.set(y);
                    it.put = true;
                }
            }
        }
    }
    // an icon's size, in whole pixels
    fn unit(&self, cx: &Cx) -> f32 {
        self.px(cx.cfg.icon)
    }

    // --- groups

    // where an open one goes: above its icon if there's room, else below
    fn panel(&self, cx: &Cx, key: &str) -> (R, usize) {
        let n = self.kids(cx, key).len().max(1);
        let cols = ((n as f32).sqrt().ceil() as usize).max(n.min(3));
        let (cw, ch) = self.cell(cx);
        let name = cx.cfg.d.group(key).map_or(0.0, |g| cx.g.width(&g.name, 14.0, 600));
        let (w, h) = ((cols as f32 * cw + 2.0 * EDGE).max(name.min(300.0) + 48.0), NAME + n.div_ceil(cols) as f32 * ch + 2.0 * EDGE);
        let (g, p) = (self.goal(), self.pads(cx));
        let o = self.off(self.scroll.to);
        let (x, y) = self.its.get(key).map_or((0.0, 0.0), |i| (g.x + p + i.x.to - o.0, g.y + p + self.top.to + i.y.to - o.1));
        let (a, half) = (self.whole(), cx.cfg.icon / 2.0 + 14.0);
        let top = if y - half - h > a.y { y - half - h } else { y + half };
        (r(self.px((x - w / 2.0).min(a.right() - w - 4.0).max(a.x + 4.0)), self.px(top.min(a.bottom() - h).max(a.y)), self.px(w), self.px(h)), cols)
    }
    // where the small ones sit in their group's icon: from its middle, and their size
    fn slot(&self, i: usize, n: usize, z: f32) -> (f32, f32, f32) {
        let (m, k) = if n <= 4 { (2, 0.36) } else { (3, 0.24) };
        let gap = z * if n <= 4 { 0.065 } else { 0.05 };
        let step = z * k + gap;
        let at = |j: usize| (j as f32 - (m - 1) as f32 / 2.0) * step;
        // two sit in the middle, not at the top
        (at(i % m), if n <= 2 { 0.0 } else { at(i / m) }, z * k)
    }
    fn merge(&mut self, cx: &mut Cx, key: &str, into: &str) {
        let d = &mut cx.cfg.d;
        d.tabs.iter_mut().for_each(|t| t.items.retain(|k| k != key));
        if let Some(g) = d.group_mut(into) {
            g.items.push(key.into());
        } else {
            let id = d.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
            let name = format!("group:{id}");
            for t in &mut d.tabs {
                t.items.iter_mut().filter(|k| *k == into).for_each(|k| *k = name.clone());
            }
            d.groups.push(Group { id, name: "Group".into(), items: vec![into.into(), key.into()] });
            if let Some(o) = self.its.get(into) {
                let (x, y) = (o.x, o.y);
                self.its.insert(name.clone(), It { name: "Group".into(), x, y, a: Sp::at(1.0), put: true, ..It::default() });
            }
        }
        for k in [key, into] {
            if let Some(it) = self.its.get_mut(k).filter(|_| gid(k).is_none()) {
                it.join = Sp { x: 0.0, v: 0.0, to: 1.0 };
            }
        }
        cx.dirty = true;
        cx.out.push(Cmd::Sync);
    }
    // out of its group, into the list right after it
    pub fn eject(&mut self, cx: &mut Cx, key: &str) {
        let Some(g) = cx.cfg.d.home(key) else { return };
        if let Some(g) = cx.cfg.d.group_mut(&g) {
            g.items.retain(|k| k != key);
        }
        cx.cfg.d.beside(key, &g, true);
        let from = self.its.get(&g).map(|i| (i.x, i.y));
        if let (Some(it), Some((x, y))) = (self.its.get_mut(key), from) {
            (it.x, it.y, it.join, it.put) = (x, y, Sp::at(0.0), true);
        }
        self.unpair(cx);
        cx.dirty = true;
        cx.out.push(Cmd::Sync);
    }
    // groups that are down to one icon
    fn unpair(&mut self, cx: &mut Cx) {
        for g in cx.cfg.d.groups.iter().filter(|g| g.items.len() < 2) {
            let at = self.its.get(&format!("group:{}", g.id)).map(|i| (i.x, i.y));
            if let (Some((x, y)), Some(it)) = (at, g.items.first().and_then(|k| self.its.get_mut(k))) {
                (it.x, it.y, it.join, it.put) = (x, y, Sp::at(0.0), true);
            }
        }
        cx.cfg.d.tidy();
    }
    pub fn ungroup(&mut self, cx: &mut Cx, key: &str) {
        let from = self.its.get(key).map(|i| (i.x, i.y));
        let Some(g) = cx.cfg.d.group(key).cloned() else {
            return;
        };
        for t in &mut cx.cfg.d.tabs {
            if let Some(i) = t.items.iter().position(|k| k == key) {
                t.items.splice(i..i + 1, g.items.clone());
            }
        }
        cx.cfg.d.groups.retain(|x| x.id != g.id);
        for k in &g.items {
            if let (Some(it), Some((x, y))) = (self.its.get_mut(k), from) {
                (it.x, it.y, it.join, it.put) = (x, y, Sp::at(0.0), true);
            }
        }
        cx.dirty = true;
        cx.out.push(Cmd::Sync);
    }
    pub fn unfold(&mut self, cx: &Cx, key: &str) {
        if self.open.as_ref().is_some_and(|o| o.key == key && o.t.to > 0.5) {
            return self.fold();
        }
        for k in self.kids(cx, key) {
            self.its.get_mut(&k).unwrap().put = false;
        }
        let up = self.panel(cx, key).0.y < self.goal().y;
        self.open = Some(Open { key: key.into(), t: Sp { x: 0.0, v: 0.0, to: 1.0 }, side: Sp::at(up as u8 as f32) });
        self.tip.to = 0.0;
        self.place(cx, false);
    }
    pub fn fold(&mut self) {
        if let Some(o) = &mut self.open {
            o.t.to = 0.0;
        }
        if matches!(&self.edit, Some((What::Group(_), _))) {
            self.edit = None;
        }
    }
    // a click anywhere else closes an open group; the desktop doesn't tell about those, so it's looked up
    pub fn watch(&mut self, cx: &Cx) -> bool {
        let Some(o) = self.open.as_ref().filter(|o| o.t.to > 0.5) else {
            return false;
        };
        let p = crate::mouse();
        let (x, y) = ((p.x - self.org.0) as f32 / self.s, (p.y - self.org.1) as f32 / self.s);
        let on = self.panel(cx, &o.key).0.has(x, y) || self.rect().has(x, y);
        let hit = !crate::quiet() && unsafe { [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) };
        if hit && !on && matches!(self.grab, Grab::No) {
            self.fold();
            self.on = true;
        }
        true
    }

    // --- what's on the desktop changed

    pub fn sync(&mut self, cx: &mut Cx) {
        let full = self.ready && self.slack(cx) < 1.0;
        let mut ents = vec![];
        for e in &cx.ents {
            if cx.cfg.d.has(&e.key) {
                ents.push((e.key.clone(), e.name.clone()));
            }
        }
        let seen: HashSet<String> = ents.iter().map(|e| e.0.clone()).collect();
        for g in &cx.cfg.d.groups {
            if g.items.iter().any(|k| seen.contains(k)) {
                ents.push((format!("group:{}", g.id), g.name.clone()));
            }
        }
        for (k, it) in self.its.iter_mut() {
            if !ents.iter().any(|e| e.0 == *k) {
                it.gone = true;
                it.a.to = 0.0;
            }
        }
        for (key, name) in &ents {
            let it = self.its.entry(key.clone()).or_default();
            it.name = name.clone();
            it.gone = false;
            let inside = cx.cfg.d.home(key).is_some();
            if inside && it.join.to < 0.5 {
                it.join.set(1.0);
            } else if !inside {
                it.join.to = 0.0;
            }
            if self.ready && self.intro.is_none() {
                it.a.to = 1.0;
            }
        }
        self.sel.retain(|k| ents.iter().any(|e| e.0 == *k));
        if self.open.as_ref().is_some_and(|o| !seen_group(cx, &seen, &o.key)) {
            self.fold();
        }
        // places of files that went away are remembered, up to a point
        let its = &self.its;
        for l in cx.cfg.d.lists().filter(|l| l.len() > 400) {
            l.retain(|k| its.contains_key(k));
        }
        if cx.cfg.d.cols <= 0.0 {
            let n = ents.len().max(1) as f32;
            cx.cfg.d.cols = (n * 2.6).sqrt().ceil().clamp(3.0, 12.0).min(n.max(1.0));
            cx.cfg.d.rows = (n / cx.cfg.d.cols).ceil().min(5.0);
        } else if self.ready && cx.cfg.d.fit {
            self.settle(cx);
        } else if full && cx.cfg.size_snap && !self.side && !self.finding && self.slack(cx) > 1.0 {
            cx.cfg.d.rows += 1.0;
            self.settle(cx);
        }
        self.place(cx, false);
    }

    pub fn open(&self) -> bool {
        self.open.is_some()
    }
    // a name is being changed
    pub fn typing(&self) -> bool {
        self.edit.is_some() && !self.finding
    }
    pub fn seeking(&self) -> bool {
        self.finding
    }

    // an icon that was let go here, from another dock or out of the menu
    pub fn land(&mut self, cx: &mut Cx, key: &str, at: Option<(i32, i32)>) {
        let d = &mut cx.cfg.d;
        let t = d.tab;
        d.tabs[t].items.push(key.into());
        let Some((x, y)) = at else { return };
        let (mx, my) = ((x - self.org.0) as f32 / self.s, (y - self.org.1) as f32 / self.s);
        let b = self.body(cx);
        let o = self.off(self.scroll.x);
        let it = It { x: Sp::at(mx - b.x + o.0), y: Sp::at(my - b.y + o.1), a: Sp::at(1.0), put: true, ..It::default() };
        self.its.insert(key.into(), it);
        match self.at(cx, mx, my) {
            Hit::Chip(i) => self.to_tab(cx, key, i),
            Hit::Item(k) if k != key => cx.cfg.d.beside(key, &k, false),
            _ => {}
        }
    }

    // --- coming in

    pub fn enter(&mut self, cx: &mut Cx, anim: bool) {
        self.ready = true;
        self.peek = false;
        self.foot.set(0.0);
        self.mini = cx.cfg.d.mini;
        self.wide.set(if self.mini { 0.0 } else { WIDE });
        let pos = cx.cfg.d.pos;
        let v = desk::screen();
        let (px, py) = pos.unwrap_or(((v.right - v.left) as f32 / 2.0 + v.left as f32, 10.0));
        self.s = dpi(px + 40.0, py + 40.0);
        let (w, h, top) = self.outer(cx, cx.cfg.d.cols, cx.cfg.d.rows);
        (self.w.to, self.h.to) = (w, h);
        (self.x.to, self.y.to) = ((px - self.org.0 as f32) / self.s, (py - self.org.1 as f32) / self.s);
        if pos.is_none() {
            // the first time: at the bottom, in the middle, or at the next edge or corner where no other dock is
            let (a, m, c) = (self.area(), cx.cfg.margin, &cx.cfg);
            let (cw, ch) = self.cell(cx);
            let taken: Vec<R> = (0..c.docks.len())
                .filter(|i| *i != c.at)
                .filter_map(|i| {
                    let (d, p) = (c.dock(i), 2.0 * c.pad);
                    let (x, y) = d.pos?;
                    Some(r((x - self.org.0 as f32) / self.s, (y - self.org.1 as f32) / self.s, p + d.cols * cw, p + d.rows * ch + top).grow(8.0))
                })
                .collect();
            let (l, t, e, b) = (a.x + m, a.y + m, a.right() - m - w, a.bottom() - m - h);
            let (x, y) = ((l + e) / 2.0, (t + b) / 2.0);
            let all = [(x, b), (x, t), (l, y), (e, y), (l, b), (e, b), (l, t), (e, t)];
            let free = |q: &(f32, f32)| !taken.iter().any(|o| q.0 < o.right() && q.0 + w > o.x && q.1 < o.bottom() && q.1 + h > o.y);
            (self.x.to, self.y.to) = all.into_iter().find(free).unwrap_or((x, y));
        }
        self.settle(cx);
        self.top.set(top);
        self.base.set(self.base_for(cx));
        for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
            s.set(s.to);
        }
        self.title.set(cx.cfg.d.title_on as u8 as f32);
        self.aim_name(cx, true);
        self.tabs.set(self.tabs_there(cx) as u8 as f32);
        self.place(cx, true);
        self.vis.to = 1.0;
        unsafe {
            let _ = ShowWindow(self.surf.h, SW_SHOWNA);
        }
        let kind = cx.cfg.kind.min(INTROS.len() - 1);
        if self.mini {
            self.fix_tile(cx);
            self.its.values_mut().for_each(|i| i.a.set(1.0));
            self.intro = None;
            if anim {
                let Nook { q, edge, a } = self.nook;
                self.vis = Sp { x: 0.0, v: 0.0, to: 1.0 };
                self.soon = 1.2;
                match (kind, edge) {
                    (1, _) => {}
                    (0 | 2, 0) => self.tile[0].x = a.x - q.w - SHADOW,
                    (0 | 2, 1) => self.tile[1].x = a.y - q.h - SHADOW,
                    (0 | 2, 2) => self.tile[0].x = a.right() + SHADOW,
                    (0 | 2, _) => self.tile[1].x = a.bottom() + SHADOW,
                    _ => {
                        let (x, y) = q.mid();
                        [x - 2.0, y - 2.0, 4.0, 4.0].iter().zip(&mut self.tile).for_each(|(v, s)| s.x = *v);
                    }
                }
            }
            return;
        }
        for it in self.its.values_mut() {
            it.a = if anim && !(1..=2).contains(&kind) { Sp::at(0.0) } else { Sp { to: 1.0, ..Sp::at(1.0) } };
        }
        self.intro = None;
        if !anim {
            return;
        }
        let (g, a) = (self.goal(), self.whole());
        let k = (cx.cfg.icon + cx.cfg.gap).min(g.h).min(g.w);
        self.small = k;
        let (x, y) = g.mid();
        let d = [x - a.x, y - a.y, a.right() - x, a.bottom() - y];
        let e = (0..4).min_by(|i, j| d[*i].total_cmp(&d[*j])).unwrap();
        // from the nearest edge, for something this big
        let out = |w: f32, h: f32| match e {
            0 => (a.x - w - SHADOW, y - h / 2.0),
            1 => (x - w / 2.0, a.y - h - SHADOW),
            2 => (a.right() + SHADOW, y - h / 2.0),
            _ => (x - w / 2.0, a.bottom() + SHADOW),
        };
        self.vis.set(1.0);
        self.intro = Some(Intro { kind, t: 0.0, open: false });
        match kind {
            0 => {
                // a small round piece slides in, then opens up into the dock
                let (sx, sy) = out(k, k);
                self.x = Sp { x: sx, v: 0.0, to: x - k / 2.0 };
                self.y = Sp { x: sy, v: 0.0, to: y - k / 2.0 };
                self.w.set(k);
                self.h.set(k);
                self.title.set(0.0);
                self.tabs.set(0.0);
            }
            2 => {
                let (sx, sy) = out(g.w, g.h);
                self.x.x = sx;
                self.y.x = sy;
            }
            3 => {
                (self.x.x, self.w.x) = (x - k / 2.0, k);
                self.title.set(0.0);
                self.tabs.set(0.0);
                self.vis = Sp { x: 0.0, v: 0.0, to: 1.0 };
            }
            _ => self.vis = Sp { x: 0.0, v: 0.0, to: 1.0 },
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
        let Some(i) = &mut self.intro else { return };
        i.t += dt;
        let (t, kind) = (i.t, i.kind);
        if kind == 0 && !i.open && t > 0.72 {
            i.open = true;
            let (w, h, _) = self.outer(cx, cx.cfg.d.cols, cx.cfg.d.rows);
            let (px, py) = cx.cfg.d.pos.unwrap_or_default();
            (self.w.to, self.h.to) = (w, h);
            (self.x.to, self.y.to) = (self.px((px - self.org.0 as f32) / self.s), self.px((py - self.org.1 as f32) / self.s));
            self.place(cx, true);
        }
        // when the first icon comes, and the time between them
        let (from, gap) = match kind {
            0 => (1.0, 0.03),
            1 | 2 => (0.0, 0.0),
            3 => (0.3, 0.03),
            4 => (0.25, 0.045),
            _ => (0.2, 0.04),
        };
        if t > from - 0.05 && matches!(kind, 0 | 3) {
            self.title.to = cx.cfg.d.title_on as u8 as f32;
            self.tabs.to = self.tabs_there(cx) as u8 as f32;
        }
        let keys = self.view(cx);
        for (i, k) in keys.iter().enumerate() {
            if t > from + i as f32 * gap {
                let it = self.its.get_mut(k).unwrap();
                if kind == 5 && it.a.to < 0.5 {
                    it.y.x = it.y.to - 160.0;
                }
                it.a.to = 1.0;
            }
        }
        let calm = [self.x, self.y, self.w, self.h, self.vis].iter().all(|s| s.rest());
        if t > from + 0.1 + keys.len() as f32 * gap && calm {
            self.intro = None;
            for it in self.its.values_mut().filter(|i| !i.gone) {
                it.a.to = 1.0;
            }
            self.settle(cx);
        }
    }

    // --- tabs

    pub fn go(&mut self, cx: &mut Cx, i: usize) {
        if i == cx.cfg.d.tab || i >= cx.cfg.d.tabs.len() {
            return;
        }
        let old = self.view(cx);
        let dir = if i > cx.cfg.d.tab { 1.0 } else { -1.0 };
        cx.cfg.d.tab = i;
        cx.dirty = true;
        self.scroll.set(0.0);
        if cx.cfg.d.tabs_on {
            self.swap = Some(Swap { old, dir, t: Sp { x: 0.0, v: 0.0, to: 1.0 } });
        }
        self.place(cx, true);
    }

    pub fn new_tab(&mut self, cx: &mut Cx) {
        let n = cx.cfg.d.tabs.len();
        if !std::mem::replace(&mut cx.cfg.d.tabs_on, true) {
            cx.out.push(Cmd::Changed);
        }
        cx.cfg.d.tabs.push(Tab { name: format!("Tab {}", n + 1), items: vec![] });
        self.go(cx, n);
        self.start(cx, What::Chip(n));
        self.settle(cx);
    }

    pub fn del_tab(&mut self, cx: &mut Cx, i: usize) {
        if cx.cfg.d.tabs.len() < 2 {
            return;
        }
        let t = cx.cfg.d.tabs.remove(i);
        if i < self.chips.len() {
            self.chips.remove(i);
        }
        let to = i.saturating_sub(1);
        cx.cfg.d.tabs[to].items.extend(t.items);
        if cx.cfg.d.tab >= i {
            cx.cfg.d.tab = cx.cfg.d.tab.saturating_sub(1);
        }
        self.scroll.set(0.0);
        self.settle(cx);
        cx.dirty = true;
    }

    pub fn to_tab(&mut self, cx: &mut Cx, key: &str, i: usize) {
        cx.cfg.d.drop(key);
        cx.cfg.d.tabs[i].items.push(key.into());
        self.unpair(cx);
        cx.dirty = true;
        cx.out.push(Cmd::Sync);
    }

    // --- renaming in place

    pub fn start(&mut self, cx: &mut Cx, what: What) {
        self.finish(cx, true);
        self.widen(cx);
        let e = match &what {
            What::Title => {
                if !std::mem::replace(&mut cx.cfg.d.title_on, true) {
                    cx.out.push(Cmd::Changed);
                }
                Edit::new(&cx.cfg.d.title, cx.cfg.name_size, 600, true)
            }
            What::Chip(i) => Edit::new(&cx.cfg.d.tabs[*i].name, 13.0 * cx.cfg.tab_k, 600, true),
            What::Find => {
                self.fold();
                self.tip.to = 0.0;
                self.foot_h = if self.top.to > 0.0 { self.top.to.clamp(32.0, 40.0) } else { 40.0 };
                self.foot.to = self.px(self.foot_h);
                (self.finding, self.pick, self.away) = (true, 0, 0.0);
                self.below = self.below.or(Some(self.y.to));
                Edit::new("", 13.5, 400, false)
            }
            What::Group(k) => match cx.cfg.d.group(k) {
                Some(g) => Edit::new(&g.name, 14.0, 600, true),
                _ => return,
            },
            What::Item(k) => match self.its.get(k) {
                Some(i) => Edit::new(&i.name, 13.0, 400, true),
                _ => return,
            },
        };
        if let What::Group(k) = &what {
            if !self.open.as_ref().is_some_and(|o| o.key == *k && o.t.to > 0.5) {
                self.unfold(cx, k);
            }
        }
        let find = what == What::Find;
        self.edit = Some((what, e));
        self.settle(cx);
        if !find {
            crate::focus(self.surf.h);
        }
    }

    // --- typing over the dock searches it

    // what's left fades and moves together, the rest fades out where it is
    fn seek(&mut self, cx: &Cx, q: &str) {
        let q = q.trim().to_lowercase();
        if q == self.query {
            return;
        }
        let was = self.view(cx);
        self.query = q;
        let now = self.view(cx);
        for k in now.iter().filter(|k| !was.contains(k)) {
            let it = self.its.get_mut(k).unwrap();
            it.hide.to = 0.0;
            if !self.left.contains(k) {
                it.hide.x = 1.0;
                it.put = false;
            }
        }
        self.left.retain(|k| !now.contains(k));
        for k in was.into_iter().filter(|k| !now.contains(k)) {
            if let Some(it) = self.its.get_mut(&k) {
                it.hide.to = 1.0;
                self.left.push(k);
            }
        }
        self.scroll.set(0.0);
        self.pick = 0;
    }
    pub fn typed(&mut self, cx: &mut Cx, c: char) {
        let free = self.ready && self.intro.is_none() && self.fall.is_none() && self.vis.to > 0.5 && self.hot != Hit::Out && matches!(self.grab, Grab::No);
        if self.edit.is_none() && free && c.is_alphanumeric() {
            self.start(cx, What::Find);
        }
        self.char(cx, c);
    }
    fn take(&mut self, cx: &mut Cx, k: &str) {
        self.finish(cx, true);
        if gid(k).is_some() {
            self.unfold(cx, k);
        } else {
            desk::open(k.into(), false);
        }
    }
    fn find_box(&self, cx: &Cx) -> R {
        let (d, b) = (self.rect(), self.body(cx));
        r(b.x + 4.0, b.bottom() + (self.foot_h - CHIP) / 2.0, d.w - 2.0 * (b.x - d.x) - 8.0, CHIP)
    }

    pub fn finish(&mut self, cx: &mut Cx, ok: bool) {
        let Some((what, e)) = self.edit.take() else {
            return;
        };
        let t = e.text().trim().to_string();
        if what == What::Find {
            (self.finding, self.asked) = (false, e.text());
            self.foot.to = 0.0;
            self.seek(cx, "");
        } else if ok && !t.is_empty() {
            match what {
                What::Title => cx.cfg.d.title = t,
                What::Chip(i) if i < cx.cfg.d.tabs.len() => cx.cfg.d.tabs[i].name = t,
                What::Group(k) => {
                    if let Some(g) = cx.cfg.d.group_mut(&k) {
                        g.name = t.clone();
                    }
                    if let Some(i) = self.its.get_mut(&k) {
                        i.name = t;
                    }
                }
                What::Item(k) => {
                    let shown = self.its.get(&k).map(|i| i.name.clone()).unwrap_or_default();
                    if let Some(to) = desk::renamed(&k, &shown, &t) {
                        // it keeps its place under the new name
                        let c = &mut cx.cfg;
                        for l in c.docks.iter_mut().chain([&mut c.d]).flat_map(|d| d.lists()) {
                            l.iter_mut().filter(|x| **x == k).for_each(|x| *x = to.clone());
                        }
                        if let Some(mut it) = self.its.remove(&k) {
                            it.name = t;
                            self.its.insert(to.clone(), it);
                        }
                        if let Some(e) = cx.ents.iter_mut().find(|e| e.key == k) {
                            e.key = to.clone();
                        }
                        if let Some(p) = c.spots.remove(&k.to_lowercase()) {
                            c.spots.insert(to.to_lowercase(), p);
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
        if self.finding {
            let l = self.view(cx);
            let (n, cols) = (l.len() as isize, self.grid(cx, l.len()).0 as isize);
            let by = match vk {
                0x0d => {
                    return match l.get(self.pick) {
                        Some(k) => self.take(cx, &k.clone()),
                        _ => {}
                    }
                }
                0x25 => -1,
                0x27 | 0x09 => 1,
                0x26 => -cols,
                0x28 => cols,
                _ => 0,
            };
            if by != 0 {
                let to = self.pick as isize + by;
                if to >= 0 && to < n {
                    self.pick = to as usize;
                    // into sight
                    let (at, _) = (self.its[&l[self.pick]].x.to, 0);
                    let (cw, ch, len) = (self.grid(cx, l.len()).2, self.grid(cx, l.len()).3, self.body(cx));
                    let (at, half, len) = if self.side { (at, cw / 2.0, len.w) } else { (self.its[&l[self.pick]].y.to, ch / 2.0, len.h) };
                    self.scroll.to = self.scroll.to.min(at - half).max(at + half - len);
                }
                return;
            }
        }
        if let Some((_, e)) = &mut self.edit {
            match e.key(vk) {
                Did::Done => self.finish(cx, true),
                Did::Cancel => self.finish(cx, false),
                Did::Typed => self.wrote(cx),
                _ => {}
            }
        }
    }
    pub fn char(&mut self, cx: &mut Cx, c: char) {
        if let Some((_, e)) = &mut self.edit {
            if e.char(c) == Did::Typed {
                self.wrote(cx);
            }
        }
    }
    fn wrote(&mut self, cx: &mut Cx) {
        let t = match &self.edit {
            Some((What::Find, e)) => e.text(),
            _ => return self.settle(cx),
        };
        if t.is_empty() {
            return self.finish(cx, true);
        }
        self.seek(cx, &t);
    }

    // --- mouse

    fn chip_box(&self, cx: &Cx, i: usize) -> R {
        let (d, p) = (self.rect(), self.pads(cx));
        let c = &self.chips[i];
        r(
            d.x + p + c.x.x,
            d.y + p + 2.0 + self.cap_now(cx) * self.above.x + 4.0 * (1.0 - self.above.x) + (self.air[1].x - 9.0) * self.row.x + c.y.x,
            c.w.x,
            self.chip(cx),
        )
    }

    pub fn at(&self, cx: &Cx, mx: f32, my: f32) -> Hit {
        if self.tucked() {
            let q = self.nook.q;
            let far = [mx - q.x, my - q.y, q.right() - mx, q.bottom() - my];
            if self.vis.to < 0.5 {
                return Hit::Out;
            }
            if cx.cfg.sizing && !cx.cfg.locked() && far.iter().all(|f| *f > -7.0) {
                // at an edge of the screen not the side that's there
                let mode = cx.cfg.d.mini_mode;
                // nor its ends, when it's as long as the dock
                let can = |i: usize| mode == FLOAT || i != self.nook.edge && !(self.same(cx) && i % 2 != self.nook.edge % 2);
                let on = |d: f32| (0..4).filter(|i| can(*i) && far[*i] < d).map(|i| 1u8 << i).sum::<u8>();
                if on(3.0) != 0 {
                    // corners reach further
                    return Hit::Rim(on(9.0));
                }
            }
            if cx.cfg.mini_click {
                let (keys, b) = (self.view(cx), self.seat());
                let on = |i: usize| {
                    let (x, y, m, there) = self.perch(b, i, keys.len());
                    there > 0.5 && (mx - x).abs().max((my - y).abs()) < m / 2.0 + 2.0
                };
                if let Some(i) = (0..keys.len()).find(|i| on(*i)) {
                    return Hit::Small(keys[i].clone());
                }
            }
            return if self.reach(cx).has(mx, my) { Hit::Mini } else { Hit::Out };
        }
        let d = self.plate(cx);
        if self.fall.is_some() {
            return if d.has(mx, my) { Hit::Empty } else { Hit::Out };
        }
        if let Some(o) = self.open.as_ref().filter(|o| o.t.to > 0.5) {
            let (a, _) = self.panel(cx, &o.key);
            if a.has(mx, my) {
                if my < a.y + NAME {
                    return Hit::Name;
                }
                let (hw, hh) = (cx.cfg.icon / 2.0 + 4.0, self.cell(cx).1 / 2.0 - 3.0);
                let on = |i: &It| (i.x.to - (mx - a.x)).abs() < hw && (i.y.to - (my - a.y)).abs() < hh;
                return self.kids(cx, &o.key).into_iter().find(|k| on(&self.its[k])).map_or(Hit::Panel, Hit::Kid);
            }
        }
        let named = cx.cfg.d.title_on && self.vis.to > 0.5 && self.title_box(cx).has(mx, my);
        // all the way at a side it leaves that side's handle free
        if named && self.back(cx) != FULL && mx - d.x >= 4.0 && d.right() - mx >= 4.0 {
            return Hit::Title;
        }
        // how far outside its outline, round corners and all
        let k = cx.cfg.radius.min(d.w / 2.0).min(d.h / 2.0);
        let (qx, qy) = ((mx - d.mid().0).abs() - d.w / 2.0 + k, (my - d.mid().1).abs() - d.h / 2.0 + k);
        let far_out = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - k;
        if far_out > 9.0 || self.vis.to < 0.5 {
            return Hit::Out;
        }
        if cx.cfg.sizing && !cx.cfg.locked() {
            // most of the handle is outside, the room inside is for moving it
            if far_out > -4.0 {
                let far = [mx - d.x, my - d.y, d.right() - mx, d.bottom() - my];
                let mut e = (0..4).filter(|i| far[*i] < 4.0).map(|i| 1u8 << i).sum::<u8>();
                if qx > 0.0 && qy > 0.0 {
                    // on the curve it's a corner, except near its ends
                    let l = qx.hypot(qy).max(0.01);
                    if qx / l > 0.35 {
                        e |= if far[0] < far[2] { 1 } else { 4 };
                    }
                    if qy / l > 0.35 {
                        e |= if far[1] < far[3] { 2 } else { 8 };
                    }
                }
                // small corners reach further
                for i in 0..4 {
                    if far[i] < 18.0 && far[i] <= far[(i + 2) % 4] {
                        e |= 1 << i;
                    }
                }
                // not the side it hangs from
                if self.rooted(cx) {
                    e &= !(1 << self.nook.edge);
                }
                if e != 0 {
                    return Hit::Edge(e);
                }
            }
        }
        if far_out > 0.0 {
            return Hit::Out;
        }
        if self.finding && self.find_box(cx).has(mx, my) {
            return Hit::Find;
        }
        if named {
            return Hit::Title;
        }
        if self.tabs_there(cx) {
            if let Some(i) = (0..self.chips.len()).find(|i| self.chip_box(cx, *i).has(mx, my)) {
                return Hit::Chip(i);
            }
        }
        let b = self.body(cx);
        if b.has(mx, my) {
            let (hw, hh) = (cx.cfg.icon / 2.0 + if cx.picking { 9.0 } else { 2.0 }, self.cell(cx).1 / 2.0 - (cx.cfg.gap / 2.0 - 2.0).max(0.0));
            let o = self.off(self.scroll.x);
            let (x, y) = (mx - b.x + o.0, my - b.y + o.1);
            for k in self.view(cx) {
                let i = &self.its[&k];
                if (i.x.to - x).abs() < hw.max(if cx.cfg.labels() { 38.0 } else { 0.0 }) && (i.y.to - y).abs() < hh {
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
            (Grab::Grow { edge, .. }, _) => *edge,
            (Grab::No, Hit::Edge(e) | Hit::Rim(e)) => *e,
            (Grab::Move { .. }, _) => return IDC_ARROW,
            (_, Hit::Find) => return IDC_IBEAM,
            (_, Hit::Title) if self.edit.as_ref().is_some_and(|e| e.0 == What::Title) => return IDC_IBEAM,
            (_, Hit::Name) if self.edit.as_ref().is_some_and(|e| matches!(e.0, What::Group(_))) => return IDC_IBEAM,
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
            crate::track(self.surf.h);
        }
        if fresh {
            crate::keys::over(self.surf.h);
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
            if let (true, Hit::Item(k)) = (self.finding, &h) {
                self.pick = self.view(cx).iter().position(|x| x == k).unwrap_or(self.pick);
            }
            self.hot = h;
            self.hot_t = 0.0;
        }
    }

    pub fn leave(&mut self) {
        self.track = false;
        crate::keys::left();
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
                if self.shake.add(mx, my) && cx.cfg.shake && self.fall.is_none() {
                    self.spill(cx);
                }
            }
            Grab::Size { edge, from, mx: sx, my: sy } => {
                let (e, f, dx, dy) = (*edge, *from, mx - *sx, my - *sy);
                self.stretch(cx, e, f, dx, dy);
            }
            Grab::Tile { ox, oy, sx, sy, live } => {
                *live |= (mx - *sx).hypot(my - *sy) > 6.0 && !cx.cfg.locked();
                if *live {
                    let (mut x, mut y) = (mx - *ox, my - *oy);
                    if cx.cfg.grid_on {
                        let ((px, py), q) = (self.to_px(x, y), self.nook.q);
                        (x, y) = align(self.dips(work(px, py)), cx.cfg.grid_n, cx.cfg.margin, x - q.w / 2.0, y - q.h / 2.0, q.w, q.h);
                        (x, y) = (x + q.w / 2.0, y + q.h / 2.0);
                    }
                    cx.cfg.d.mini_at = Some(self.to_px(x, y));
                }
            }
            Grab::Grow { edge, size, at, sx, sy } => {
                let (e, z0, at, dx, dy) = (*edge, *size, *at, mx - *sx, my - *sy);
                let by = [(1, -dx), (2, -dy), (4, dx), (8, dy)].into_iter().filter(|q| e & q.0 != 0).map(|q| q.1);
                if cx.cfg.d.mini_mode != FLOAT {
                    // both ends move, it stays where it is
                    let one = |lo: u8, hi: u8, d: f32| if e & lo != 0 { -d } else { d * (e & hi != 0) as u8 as f32 };
                    let (x, y) = (one(1, 4, dx), one(2, 8, dy));
                    let side = self.nook.edge % 2 == 0;
                    let (l, c, ends, top) = if side { (y, x, 10, 5) } else { (x, y, 5, 10) };
                    let d = &mut cx.cfg.d;
                    let (w, h, lw, lh) = if d.mini_mode == ISLE { (&mut d.isle_w, &mut d.isle_h, ISLE_W, ISLE_H) } else { (&mut d.ext_w, &mut d.ext_h, EXT_W, EXT_H) };
                    if e & ends != 0 {
                        *w = (at.0 + 2.0 * l).round().clamp(lw.0, lw.1);
                    }
                    if e & top != 0 {
                        *h = (at.1 + c).round().clamp(lh.0, lh.1);
                    }
                    return;
                }
                let z = (z0 + by.max_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap_or(0.0)).round().clamp(MINI_MIN, MINI_MAX);
                cx.cfg.d.mini_size = z;
                // the other side stays where it is
                let half = (z - z0) / 2.0 * self.s;
                let way = |lo: u8, hi: u8| {
                    if e & hi != 0 {
                        half
                    } else if e & lo != 0 {
                        -half
                    } else {
                        0.0
                    }
                };
                cx.cfg.d.mini_at = Some((at.0 + way(1, 4), at.1 + way(2, 8)));
            }
            Grab::Item { key, sx, sy, live, .. } => {
                if !*live && (mx - *sx).hypot(my - *sy) > 6.0 {
                    *live = true;
                }
                if !*live {
                    return;
                }
                let key = key.clone();
                if self.tap {
                    // what's selected goes along
                    self.sel.insert(key.clone());
                }
                if let Some(home) = cx.cfg.d.home(&key) {
                    let (a, cols) = self.panel(cx, &home);
                    if a.grow(8.0).has(mx, my) {
                        // around inside its group
                        let kids = self.kids(cx, &home);
                        let (cw, ch) = self.cell(cx);
                        let (c, l) = (((mx - a.x - EDGE) / cw).max(0.0) as usize, ((my - a.y - NAME - EDGE) / ch).max(0.0) as usize);
                        let to = kids[(l * cols + c.min(cols - 1)).min(kids.len() - 1)].clone();
                        if to != key {
                            let l = &mut cx.cfg.d.group_mut(&home).unwrap().items;
                            let (i, j) = (l.iter().position(|k| *k == key).unwrap(), l.iter().position(|k| *k == to).unwrap());
                            let k = l.remove(i);
                            l.insert(j, k);
                            cx.dirty = true;
                        }
                        return;
                    }
                    // pulled out of it: from here on it's one of the dock's own
                    let b = self.body(cx);
                    self.fold();
                    if let Some(g) = cx.cfg.d.group_mut(&home) {
                        g.items.retain(|k| *k != key);
                    }
                    cx.cfg.d.beside(&key, &home, true);
                    let o = self.off(self.scroll.x);
                    let it = self.its.get_mut(&key).unwrap();
                    (it.x, it.y) = (Sp::at(it.x.x + a.x - b.x + o.0), Sp::at(it.y.x + a.y - b.y + o.1));
                    (it.join, it.put) = (Sp::at(0.0), true);
                    self.unpair(cx);
                    cx.dirty = true;
                    cx.out.push(Cmd::Sync);
                }
                if !self.rect().grow(30.0).has(mx, my) && (cx.cfg.desk || !key.starts_with("::")) && gid(&key).is_none() {
                    // out of the dock: from here on it's a normal drag to any other app
                    self.grab = Grab::No;
                    self.hot = Hit::Out;
                    self.aim = Aim::default();
                    cx.out.push(Cmd::DragOut(key));
                    return;
                }
                self.aim_at(cx, &key);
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
        let sel = cx.cfg.d.tab;
        let t = cx.cfg.d.tabs.remove(from);
        cx.cfg.d.tabs.insert(to, t);
        let c = self.chips.remove(from);
        self.chips.insert(to, c);
        cx.cfg.d.tab = if sel == from {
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

    // where the icon in hand would go; onto another one only from right over it
    fn aim_at(&mut self, cx: &Cx, key: &str) {
        let b = self.body(cx);
        let keys = self.view(cx);
        let Some(now) = keys.iter().position(|k| k == key).filter(|_| b.grow(12.0).has(self.mx, self.my)) else {
            self.aim = Aim::default();
            return;
        };
        let Grab::Item { ox, oy, .. } = &self.grab else {
            return;
        };
        let o = self.off(self.scroll.x);
        let (x, y) = (self.mx - b.x - ox + o.0, self.my - b.y - oy + o.1);
        let (cols, rows, cw, ch, _) = self.grid(cx, keys.len());
        let (c, l) = ((x.max(0.0) / cw) as usize, (y.max(0.0) / ch) as usize);
        let to = if self.side { c / cols * cols * rows + l.min(rows - 1) * cols + c % cols } else { l * cols + c.min(cols - 1) }.min(keys.len() - 1);
        let onto = keys.get(to).filter(|k| to != now && gid(key).is_none() && !(self.sel.contains(key) && self.sel.contains(*k))).filter(|k| {
            let i = &self.its[*k];
            (i.x.to - x).hypot(i.y.to - y) < cx.cfg.icon * 0.36
        });
        if !self.aim.live || self.aim.to != to || self.aim.onto.as_ref() != onto {
            self.aim = Aim { to, onto: onto.cloned(), t: 0.0, ready: false, live: true };
        }
    }

    fn reorder(&mut self, cx: &mut Cx, key: &str, to: usize) {
        let keys = self.view(cx);
        let Some(now) = keys.iter().position(|k| k == key) else {
            return;
        };
        if to != now && to < keys.len() {
            cx.cfg.d.beside(key, &keys[to], to > now);
            cx.dirty = true;
        }
    }

    // --- shaken too hard

    fn spill(&mut self, cx: &Cx) {
        self.fold();
        let b = self.body(cx);
        let k = self.unit(cx) / 2.0;
        let mut at = vec![];
        for key in self.view(cx) {
            let i = &self.its[&key];
            let o = self.off(self.scroll.x);
            let (x, y) = (i.x.x - o.0, i.y.x - o.1);
            if y > 0.0 && y < b.h && x > 0.0 && x < b.w {
                at.push((key, b.x + x, b.y + y));
            }
        }
        self.fall = Some(Fall::new(at, k * 0.92));
        self.hot = Hit::Empty;
    }

    fn falling(&mut self, cx: &Cx, dt: f32) {
        let d = self.plate(cx);
        let still = !matches!(self.grab, Grab::Move { .. }) && self.x.rest() && self.y.rest();
        let end = self.whole().bottom() + 90.0;
        let Some(f) = &mut self.fall else { return };
        f.calm = if still { f.calm + dt } else { 0.0 };
        let round = (cx.cfg.radius - 4.0).clamp(0.0, (d.w.min(d.h) / 2.0 - 4.0).max(0.0));
        f.step(dt, r(d.x + 4.0, d.y + 4.0, d.w - 8.0, d.h - 8.0), round, end);

        if f.calm > 3.0 {
            self.gather(cx);
        }
    }
    // everything goes back to its place
    fn gather(&mut self, cx: &Cx) {
        let Some(f) = self.fall.take() else { return };
        let (b, o, end) = (self.body(cx), self.off(self.scroll.x), self.whole().bottom() + 90.0);
        for q in f.all {
            if let Some(i) = self.its.get_mut(&q.key) {
                (i.x.x, i.x.v) = (q.x - b.x + o.0, 0.0);
                (i.y.x, i.y.v) = (q.y.min(end) - b.y + o.1, 0.0);
                // the short way round
                let full = std::f32::consts::TAU;
                i.rot = Sp { x: (q.a + full / 2.0).rem_euclid(full) - full / 2.0, v: 0.0, to: 0.0 };
            }
        }
        self.home = 1.6;
    }

    fn edge(&self, cx: &Cx, x: f32, y: f32, w: f32, h: f32) -> (f32, f32, u8) {
        nearest(self.area(), cx.cfg.margin, x, y, w, h)
    }

    fn carry(&mut self, cx: &mut Cx, x: f32, y: f32) {
        let (w, h) = (self.w.to, self.h.to);
        (self.x.to, self.y.to) = (x, y);
        let z = self.whole();
        cx.cfg.d.stick = 0;
        let (mut x, mut y) = (x.min(z.right() - 40.0).max(z.x - w + 40.0), y.min(z.bottom() - 40.0).max(z.y - h + 40.0));
        if cx.cfg.grid_on {
            (x, y) = align(self.area(), cx.cfg.grid_n, cx.cfg.margin, x, y, w, h);
        }
        if cx.cfg.edge_snap {
            (x, y, cx.cfg.d.stick) = self.edge(cx, x, y, w, h);
        }
        (self.x.to, self.y.to) = (self.px(x), self.px(y));
    }

    fn stretch(&mut self, cx: &mut Cx, e: u8, f: R, dx: f32, dy: f32) {
        let (cw, ch) = self.cell(cx);
        let p = self.pads(cx);
        let a = self.whole();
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
        // whole ones, or all the way to where the screen or the taskbar ends
        let (free, m) = (self.area(), if cx.cfg.edge_snap { cx.cfg.margin } else { 0.0 });
        let near = |k: f32, hi: f32, end: f32| {
            if !snap {
                return k.min(hi).max(1.0);
            }
            let ends = [end, if m > 0.0 { end } else { hi }];
            let whole = k.round().min(hi.floor());
            ends.into_iter().fold(whole, |b, q| if q <= hi + 0.01 && (q - k).abs() < (b - k).abs() { q } else { b }).max(1.0)
        };
        let (hi_w, hi_h) = (if e & 1 != 0 { f.right() - a.x } else { a.right() - f.x }, if e & 2 != 0 { f.bottom() - a.y } else { a.bottom() - f.y });
        if e & 5 != 0 {
            let k = (w - 2.0 * p) / cw;
            let hi = (hi_w - 2.0 * p) / cw;
            let end = if e & 1 != 0 { f.right() - free.x } else { free.right() - f.x } - m;
            cx.cfg.d.cols = near(k, hi, (end - 2.0 * p) / cw);
        }
        // and what's below the icons
        let top = self.outer(cx, cx.cfg.d.cols, 1.0).2 + self.base_for(cx);
        if e & 10 != 0 {
            let k = (h - 2.0 * p - top) / ch;
            let hi = (hi_h - 2.0 * p - top) / ch;
            let end = if e & 2 != 0 { f.bottom() - free.y } else { free.bottom() - f.y } - m;
            cx.cfg.d.rows = near(k, hi, (end - 2.0 * p - top) / ch);
        }
        if cx.cfg.d.fit {
            if e & 5 == 0 {
                // taller means fewer columns
                cx.cfg.d.cols = self.count(cx).max(1).div_ceil((cx.cfg.d.rows + 0.02).max(1.0) as usize) as f32;
            }
            self.refit(cx);
        }
        let (w, h, top) = self.outer(cx, cx.cfg.d.cols, cx.cfg.d.rows);
        self.w.to = w;
        self.h.to = h;
        self.top.to = top;
        self.base.to = self.base_for(cx);
        self.x.to = if e & 1 != 0 { f.right() - w } else { f.x };
        self.y.to = if e & 2 != 0 { f.bottom() - h } else { f.y };
    }

    pub fn down(&mut self, cx: &mut Cx, l: isize, dbl: bool) {
        self.mouse(cx, l);
        // right after they were called back, a second click isn't meant for an icon
        if self.intro.is_some() || self.home > 1.0 {
            return;
        }
        if self.fall.is_some() && self.hot != Hit::Out {
            return self.gather(cx);
        }
        // the rest of a double click on the button isn't for what came up there
        if self.spread() && self.since < if dbl { 0.7 } else { 0.25 } {
            return;
        }
        let (mx, my) = (self.mx, self.my);
        let ctrl = held(VK_CONTROL.0);
        (self.from, self.tap) = ((mx, my), ctrl || cx.picking);
        if self.tucked() {
            self.opened = dbl;
            let (x, y) = self.nook.q.mid();
            self.grab = match self.hot {
                Hit::Rim(edge) if cx.cfg.d.mini_mode != FLOAT => {
                    let q = self.nook.q;
                    Grab::Grow { edge, size: 0.0, at: if self.nook.edge % 2 == 0 { (q.h, q.w) } else { (q.w, q.h) }, sx: mx, sy: my }
                }
                Hit::Rim(edge) => Grab::Grow { edge, size: self.tile_size(cx), at: self.to_px(x, y), sx: mx, sy: my },
                Hit::Mini | Hit::Small(_) => Grab::Tile { ox: mx - x, oy: my - y, sx: mx, sy: my, live: false },
                _ => return,
            };
            return crate::hold(self.surf.h);
        }
        if self.finding {
            if let (Hit::Item(k), false) = (&self.hot, self.tap) {
                self.its.get_mut(k).unwrap().press.to = 1.0;
                self.chosen = Some(k.clone());
                return crate::hold(self.surf.h);
            }
        }
        // a click inside the field moves the caret, anywhere else ends the renaming
        if self.edit.is_some() {
            let on = match &self.edit.as_ref().unwrap().0 {
                What::Title => self.hot == Hit::Title,
                What::Chip(i) => self.hot == Hit::Chip(*i),
                What::Item(_) => self.tip_box().has(mx, my),
                What::Group(_) => self.hot == Hit::Name,
                What::Find => self.hot == Hit::Find,
            };
            if on {
                let e = &mut self.edit.as_mut().unwrap().1;
                if dbl {
                    e.all()
                } else {
                    e.press(mx, &cx.g)
                }
                crate::hold(self.surf.h);
                return;
            }
            self.finish(cx, true);
        }
        self.opened = false;
        self.aim = Aim::default();
        self.shake = Shake { at: [mx, my], ..Default::default() };
        if let Some(o) = &self.open {
            let on = matches!(self.hot, Hit::Kid(_) | Hit::Name | Hit::Panel) || self.hot == Hit::Item(o.key.clone());
            if !on {
                self.fold();
            }
        }
        let free = !cx.cfg.locked();
        let hand = Grab::Move { ox: mx - self.x.to, oy: my - self.y.to };
        self.grab = match self.hot.clone() {
            Hit::Out => return,
            Hit::Edge(edge) => Grab::Size { edge, from: self.goal(), mx, my },
            Hit::Name if dbl => {
                let k = self.open.as_ref().unwrap().key.clone();
                return self.start(cx, What::Group(k));
            }
            Hit::Name | Hit::Panel | Hit::Find => return,
            Hit::Kid(key) => {
                let a = self.panel(cx, &cx.cfg.d.home(&key).unwrap()).0;
                let it = self.its.get_mut(&key).unwrap();
                it.press.to = 1.0;
                if dbl && !cx.cfg.single && !self.tap {
                    desk::open(key.clone(), false);
                }
                self.opened |= dbl;
                Grab::Item { ox: mx - a.x - it.x.x, oy: my - a.y - it.y.x, key, sx: mx, sy: my, live: false }
            }
            _ if held(VK_MENU.0) && free => hand,
            // a rectangle around icons
            Hit::Empty | Hit::Title if ctrl => return cx.out.push(Cmd::Band),
            Hit::Title if dbl => return self.start(cx, What::Title),
            Hit::Chip(i) if dbl => return self.start(cx, What::Chip(i)),
            Hit::Chip(i) => {
                let ox = mx - self.chip_box(cx, i).x;
                self.go(cx, i);
                Grab::Chip { i, ox, sx: mx, live: false }
            }
            Hit::Item(key) => {
                let b = self.body(cx);
                let o = self.off(self.scroll.x);
                let it = self.its.get_mut(&key).unwrap();
                it.press.to = 1.0;
                if dbl && !cx.cfg.single && !self.tap && gid(&key).is_none() {
                    self.opened = true;
                    desk::open(key.clone(), false);
                }
                // the second click of a double click must not open it twice
                self.opened |= dbl;
                Grab::Item { ox: mx - b.x + o.0 - it.x.x, oy: my - b.y + o.1 - it.y.x, key, sx: mx, sy: my, live: false }
            }
            _ if free => hand,
            _ => {
                if cx.picking {
                    cx.out.push(Cmd::Unselect);
                }
                return;
            }
        };
        crate::hold(self.surf.h);
    }

    pub fn up(&mut self, cx: &mut Cx) {
        if let Some((_, e)) = &mut self.edit {
            e.lift();
        }
        let g = std::mem::replace(&mut self.grab, Grab::No);
        let (hand, from) = (matches!(g, Grab::Move { .. } | Grab::Tile { live: true, .. }), (cx.cfg.d.pos, cx.cfg.d.mini_at));
        if let Some(k) = self.chosen.take() {
            if self.hot == Hit::Item(k.clone()) {
                self.take(cx, &k);
            }
        }
        for it in self.its.values_mut() {
            it.press.to = 0.0;
        }
        match g {
            Grab::Item { key, live, .. } => {
                let aim = std::mem::take(&mut self.aim);
                if live {
                    // the others that are selected do the same
                    let mut rest = if self.sel.contains(&key) { self.chosen(cx) } else { vec![] };
                    rest.retain(|k| *k != key);
                    let sel = self.sel.contains(&key);
                    if let Hit::Chip(i) = self.at(cx, self.mx, self.my) {
                        self.to_tab(cx, &key, i);
                        rest.iter().for_each(|k| self.to_tab(cx, k, i));
                    } else if let (true, Some(k)) = (aim.ready, aim.onto) {
                        self.merge(cx, &key, &k);
                        for q in rest.iter().filter(|q| gid(q).is_none() && **q != k) {
                            self.free(cx, q);
                            let into = cx.cfg.d.home(&key).unwrap_or(k.clone());
                            self.merge(cx, q, &into);
                        }
                    } else if aim.live {
                        self.reorder(cx, &key, aim.to);
                        if !rest.is_empty() {
                            self.gather_to(cx, &key, rest);
                        }
                    }
                    if sel {
                        cx.out.push(Cmd::Follow(key));
                    }
                } else if self.tap {
                    self.pick(&key);
                } else if gid(&key).is_some() {
                    if !self.opened {
                        self.unfold(cx, &key);
                    }
                } else if cx.cfg.single && !self.opened {
                    desk::open(key, false);
                }
            }
            Grab::Move { .. } => {
                // a click beside the icons
                if cx.picking && (self.mx - self.from.0).hypot(self.my - self.from.1) < 4.0 {
                    cx.out.push(Cmd::Unselect);
                }
                self.rescale();
                if self.peek && !cx.cfg.d.tabs_hide {
                    self.peek = false;
                }
                let q = self.goal();
                (self.x.to, self.y.to) = if cx.cfg.d.stick == 0 { self.fit(q.x, q.y, q.w, q.h) } else { (q.x, q.y) };
                if self.mini && cx.cfg.d.mini_mode != FLOAT {
                    self.moor(cx, None);
                    self.settle(cx);
                } else {
                    let was = cx.cfg.d.pos;
                    self.keep(cx);
                    let d = &mut cx.cfg.d;
                    if let (Some(a), Some(b), Some(m)) = (was, d.pos, &mut d.mini_at) {
                        *m = (m.0 + b.0 - a.0, m.1 + b.1 - a.1);
                    }
                    if self.mini {
                        self.tether(cx);
                    }
                }
            }
            Grab::Size { .. } if self.mini && cx.cfg.d.mini_mode != FLOAT => {
                self.moor(cx, Some(self.nook.edge));
                self.settle(cx);
            }
            Grab::Size { .. } => {
                if cx.cfg.edge_snap {
                    self.settle(cx);
                } else {
                    self.keep(cx);
                }
                if self.mini {
                    self.tether(cx);
                }
            }
            Grab::Tile { live: false, .. } => match self.hot.clone() {
                Hit::Small(k) if gid(&k).is_none() => {
                    if !self.opened {
                        desk::open(k, false);
                    }
                }
                _ => self.widen(cx),
            },
            Grab::Tile { .. } => {
                let (x, y) = self.find_nook(cx).q.mid();
                cx.cfg.d.mini_at = Some(self.to_px(x, y));
                self.follow(cx);
                // it may be on another screen now
                self.rescale();
                self.follow(cx);
                self.settle(cx);
            }
            Grab::Grow { .. } => self.settle(cx),
            _ => {}
        }
        // put somewhere else by hand, that's its place now
        if hand && from != (cx.cfg.d.pos, cx.cfg.d.mini_at) {
            cx.cfg.d.was = None;
        }
        unsafe {
            let _ = ReleaseCapture();
        }
        self.point(cx);
    }

    pub fn wheel(&mut self, cx: &mut Cx, d: f32) {
        if self.tucked() {
            return;
        }
        if matches!(self.hot, Hit::Chip(_)) {
            let (i, n) = (cx.cfg.d.tab as isize - d.signum() as isize, cx.cfg.d.tabs.len() as isize);
            self.go(cx, i.clamp(0, n - 1) as usize);
            return;
        }
        let m = self.slack(cx);
        self.scroll.to = (self.scroll.to - d * if self.side { self.grid(cx, 1).2 } else { self.grid(cx, 1).3 }).clamp(0.0, m);
        if m > 0.0 {
            self.bar.x = 1.0;
        }
    }

    // --- context menus

    pub fn menu(&mut self, cx: &mut Cx, l: isize) -> Vec<Entry> {
        self.mouse(cx, l);
        self.finish(cx, true);
        self.tip.to = 0.0;
        if self.fall.is_some() && self.hot != Hit::Out {
            self.gather(cx);
            return vec![];
        }
        let e = Entry::new;
        let docks = |cx: &Cx, k: &str| -> Vec<Entry> {
            (0..cx.cfg.docks.len()).filter(|i| *i != cx.cfg.at).map(|i| e(&cx.cfg.dock(i).title, "", Cmd::ToDock(k.into(), i))).collect()
        };
        let mut m = vec![];
        let place = match self.hot {
            Hit::Chip(_) => 2,
            Hit::Item(_) | Hit::Kid(_) | Hit::Name | Hit::Panel => 1,
            _ => 0,
        };
        match self.hot.clone() {
            Hit::Out => {
                let p = crate::mouse();
                desk::desk_menu(p.x, p.y);
                return m;
            }
            Hit::Item(k) if gid(&k).is_some() => {
                m.push(e("Open", "\u{E8E5}", Cmd::Unfold(k.clone())));
                m.push(e("Rename Group", "\u{E8AC}", Cmd::Rename(What::Group(k.clone()))));
                if cx.cfg.d.tabs_on && cx.cfg.d.tabs.len() > 1 {
                    let kids = cx.cfg.d.tabs.iter().enumerate().map(|(i, t)| e(&t.name, "", Cmd::ToTab(k.clone(), i)).tick(i == cx.cfg.d.tab)).collect();
                    m.push(e("Move To Tab", "\u{E8DE}", Cmd::Nothing).kids(kids));
                }
                if cx.cfg.docks.len() > 1 {
                    m.push(e("Move To Dock", "\u{E8AB}", Cmd::Nothing).kids(docks(cx, &k)));
                }
                if cx.cfg.desk {
                    m.push(e("Put On Desktop", "\u{E738}", Cmd::Put(k.clone(), cx.cfg.at, false)));
                }
                m.push(e("Ungroup", "\u{E7A7}", Cmd::Ungroup(k)));
                m.push(Entry::line());
            }
            Hit::Name | Hit::Panel => {
                let k = self.open.as_ref().unwrap().key.clone();
                m.push(e("Rename Group", "\u{E8AC}", Cmd::Rename(What::Group(k.clone()))));
                m.push(e("Ungroup", "\u{E7A7}", Cmd::Ungroup(k)));
                m.push(Entry::line());
            }
            Hit::Item(k) | Hit::Kid(k) => {
                let sys = k.starts_with("::");
                m.push(e("Open", "\u{E8E5}", Cmd::Open(k.clone(), false)));
                if k.contains("645FF040") {
                    m.push(e("Empty Recycle Bin", "\u{E74D}", Cmd::EmptyBin));
                }
                if !sys {
                    let low = k.to_lowercase();
                    if [".exe", ".lnk", ".bat", ".cmd", ".msi"].iter().any(|x| low.ends_with(x)) {
                        m.push(e("Run As Administrator", "\u{E7EF}", Cmd::Open(k.clone(), true)));
                    }
                    m.push(e("Open File Location", "\u{E838}", Cmd::Reveal(k.clone())));
                    m.push(Entry::line());
                    m.push(e("Copy Path", "\u{E8C8}", Cmd::Copy(k.clone())));
                    m.push(e("Rename", "\u{E8AC}", Cmd::Rename(What::Item(k.clone()))));
                }
                if cx.cfg.d.tabs_on && cx.cfg.d.tabs.len() > 1 {
                    let kids = cx.cfg.d.tabs.iter().enumerate().map(|(i, t)| e(&t.name, "", Cmd::ToTab(k.clone(), i)).tick(i == cx.cfg.d.tab)).collect();
                    m.push(e("Move To Tab", "\u{E8DE}", Cmd::Nothing).kids(kids));
                }
                if cx.cfg.docks.len() > 1 {
                    m.push(e("Move To Dock", "\u{E8AB}", Cmd::Nothing).kids(docks(cx, &k)));
                }
                let more = (0..cx.cfg.docks.len()).any(|i| i != cx.cfg.at && cx.cfg.dock(i).has(&k));
                if more {
                    m.push(e("Remove", "\u{E738}", Cmd::Put(k.clone(), cx.cfg.at, false)));
                } else if cx.cfg.desk {
                    m.push(e("Put On Desktop", "\u{E738}", Cmd::Put(k.clone(), cx.cfg.at, false)));
                }
                if cx.cfg.d.home(&k).is_some() {
                    m.push(e("Remove From Group", "\u{E7A7}", Cmd::Eject(k.clone())));
                }
                if !sys {
                    m.push(e("Delete", "\u{E74D}", Cmd::Delete(k.clone())).red());
                    m.push(Entry::line());
                    m.push(e("Properties", "\u{E946}", Cmd::Props(k)));
                }
            }
            Hit::Chip(i) => {
                let n = cx.cfg.d.tabs.len();
                m.push(e("New Tab", "\u{E710}", Cmd::NewTab));
                m.push(e("Rename Tab", "\u{E8AC}", Cmd::Rename(What::Chip(i))));
                if i > 0 {
                    m.push(e("Move Left", "\u{E76B}", Cmd::MoveTab(i, i - 1)));
                }
                if i + 1 < n {
                    m.push(e("Move Right", "\u{E76C}", Cmd::MoveTab(i, i + 1)));
                }
                if n > 1 {
                    m.push(e("Delete Tab", "\u{E74D}", Cmd::DelTab(i)).red());
                }
                m.push(Entry::line());
                m.push(e("Hide Tabs", "\u{ED1A}", Cmd::Flag(crate::Flag::Tabs)));
                m.push(e("Auto-Hide Tabs", "\u{E7B3}", Cmd::Flag(crate::Flag::TabsHide)).flip(cx.cfg.d.tabs_hide));
            }
            _ => {
                let c = &cx.cfg;
                m.push(e("Task Manager", "\u{E9D9}", Cmd::Tasks));
                m.push(Entry::line());
                m.push(e("Add Items", "\u{E8B3}", Cmd::Pick));
                m.push(e("New Folder", "\u{E8F4}", Cmd::NewFolder));
                m.push(e("New Tab", "\u{E710}", Cmd::NewTab));
                m.push(e("New Dock", "\u{E8A9}", Cmd::NewDock));
                m.push(e("Rename Dock", "\u{E8AC}", Cmd::Rename(What::Title)));
                if cx.cfg.docks.len() > 1 {
                    m.push(e("Remove Dock", "\u{E74D}", Cmd::DelDock(cx.cfg.at)));
                }
                m.push(e("Refresh", "\u{E72C}", Cmd::Refresh));
                m.extend(cx.undos());
                let (n, i) = if c.locked() { ("Unlock", "\u{E785}") } else { ("Lock", "\u{E72E}") };
                m.push(e(n, i, Cmd::Flag(crate::Flag::Lock)));
                m.push(e("Snap To Grid", "\u{F0E2}", Cmd::Flag(crate::Flag::Grid)).flip(c.grid_on));
                if c.d.mini {
                    m.push(e("Normal Dock", "\u{E740}", Cmd::Flag(crate::Flag::Mini)));
                    let mut l: Vec<Entry> = MINIS.iter().enumerate().map(|(i, n)| e(n, "", Cmd::Mini(i)).one(c.d.mini_mode == i)).collect();
                    l.push(Entry::line());
                    l.push(e("Open On Hover", "", Cmd::Flag(crate::Flag::MiniHover)).flip(c.hover()));
                    m.push(e("Minidock Style", "\u{E80A}", Cmd::Nothing).kids(l));
                } else {
                    m.push(e("Minidock", "\u{E73F}", Cmd::Flag(crate::Flag::Mini)));
                }
                m.push(Entry::line());
                let bg = ["Solid", "Acrylic", "Liquid Glass"].iter().enumerate().map(|(i, n)| e(n, "", Cmd::Mode(i)).one(c.mode == i)).collect();
                m.push(e("Background", "\u{E790}", Cmd::Nothing).kids(bg));
                if !c.profs.is_empty() {
                    let l = c.profs.iter().enumerate().map(|(i, q)| e(&q.name, "", Cmd::Wear(i)).one(c.wears(&q.set))).collect();
                    m.push(e("Profiles", "\u{E748}", Cmd::Nothing).kids(l));
                }
                use crate::Flag::*;
                // with sizes that snap to the icons there's nothing to fit
                let snap = c.size_snap;
                let show: [(&str, crate::Flag, bool); 6] = [
                    ("Desktop Mode", Desk, c.desk),
                    ("Name", Title, c.d.title_on),
                    ("Tabs", Tabs, c.d.tabs_on),
                    ("Icon Names", Labels, c.labels()),
                    ("Outline", Outline, c.line()),
                    ("Fit All Items", Fit, c.d.fit),
                ];
                let show = show.into_iter().filter(|q| !(snap && q.1 == Fit)).map(|(n, f, on)| e(n, "", Cmd::Flag(f)).flip(on)).collect();
                m.push(e("View", "\u{E7B3}", Cmd::Nothing).kids(show));
                let (mut l, more) = (crate::items::trim(c, place, m), crate::items::more(c));
                if !more.is_empty() {
                    l.push(Entry::line());
                    l.extend(more);
                    l.push(Entry::line());
                }
                m = l;
            }
        }
        m.push(e("Settings", "\u{E713}", Cmd::Settings));
        m.push(Entry::line());
        m.push(e("Quit DockDesk", "\u{E7E8}", Cmd::Quit));
        // what was added is only in the menu of a dock, under names of its own there
        crate::items::trim(&cx.cfg, place, m)
    }

    // --- every frame

    fn tip_box(&self) -> R {
        let w = self.tip_at.2.x;
        r(self.tip_at.0.x - w / 2.0, self.tip_at.1.x, w, 30.0)
    }

    // tabs that hide come out while the mouse is near the top
    fn peeking(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let d = &cx.cfg.d;
        let mut want = false;
        if self.below.is_some() {
            return false;
        }
        if d.tabs_on && d.tabs_hide && self.intro.is_none() && self.fall.is_none() {
            let near = self.my < self.y.x + self.pads(cx) + self.top.x + if self.peek { 14.0 } else { 6.0 };
            want = near
                && matches!(self.hot, Hit::Title | Hit::Chip(_) | Hit::Item(_) | Hit::Empty | Hit::Edge(_))
                && !matches!(self.grab, Grab::Size { .. } | Grab::Move { .. });
            want |= matches!(self.grab, Grab::Chip { .. }) || matches!(&self.edit, Some((What::Chip(_), _)));
        }
        if want == self.peek {
            self.peek_t = 0.0;
            return false;
        }
        self.peek_t += dt;
        if self.peek_t > if want { 0.05 } else { 0.3 } {
            self.low = self.goal().mid().1 > self.area().mid().1 && (want || self.low);
            self.peek = want;
            self.settle(cx);
        }
        true
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if !self.ready {
            return false;
        }
        self.turned(cx);
        let mut mv = self.peeking(cx, dt) | self.tend(cx, dt);
        self.intro_step(cx, dt);
        let intro = self.intro;
        if intro.is_none() {
            self.title.to = cx.cfg.d.title_on as u8 as f32;
            self.tabs.to = self.tabs_there(cx) as u8 as f32;
            // it was taken to another edge
            if self.base.to != self.base_for(cx) {
                self.settle(cx);
            }
        }
        self.aim_name(cx, false);
        if intro.is_none_or(|i| i.kind != 0) {
            self.place(cx, false);
            let v = self.scroll.to.clamp(0.0, self.slack(cx));
            // while an icon is held at the end it moves by less than a pixel at a time
            self.scroll.to = if self.aim.live { v } else { self.px(v) };
        }
        let follow = matches!(self.grab, Grab::Move { .. }) || (matches!(self.grab, Grab::Size { .. }) && !cx.cfg.size_snap);
        let mut roam = self.stow(cx, dt);
        let mut slow = 16.0;
        match intro {
            Some(Intro { kind: 0, open: false, .. }) => {
                roam |= self.x.step(dt, 7.5) | self.y.step(dt, 7.5);
            }
            Some(Intro { kind: 0 | 3, .. }) => {
                // position and size share one motion, or the edges would wobble against each other
                for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h] {
                    roam |= s.bounce(dt, 11.5, 0.72);
                }
                slow = 14.0;
            }
            Some(i) => {
                roam |= self.x.step(dt, 7.0) | self.y.step(dt, 7.0);
                slow = if i.kind == 1 { 5.5 } else { 12.0 };
            }
            _ => {
                // from one line of the grid to the next it glides
                let k = match follow {
                    true if cx.cfg.grid_on && matches!(self.grab, Grab::Move { .. }) => 34.0,
                    true => 60.0,
                    _ => 19.0,
                };
                for s in [&mut self.x, &mut self.y, &mut self.w, &mut self.h, &mut self.top, &mut self.foot, &mut self.base] {
                    roam |= s.step(dt, k);
                }
            }
        }
        roam |= intro.is_some();
        self.out.to = (self.back(cx) != FULL) as u8 as f32;
        self.name_w.to = self.name_wide(cx);
        if self.name_w.x == 0.0 {
            self.name_w.set(self.name_w.to);
        }
        self.name_x.to = cx.cfg.name_x.clamp(0.0, 1.0);
        (self.air[0].to, self.air[1].to) = (cx.cfg.name_near, cx.cfg.name_edge);
        mv |= self.air[0].step(dt, 19.0) | self.air[1].step(dt, 19.0);
        mv |= self.out.step(dt, 20.0) | self.name_w.step(dt, 40.0) | self.name_x.step(dt, 40.0);
        mv |= self.above.step(dt, 19.0) | self.row.step(dt, 19.0) | self.under.step(dt, 19.0);
        mv |= self.title.step(dt, 20.0) | self.tabs.step(dt, 22.0) | self.scroll.step(dt, 20.0) | self.vis.step(dt, slow);
        self.bar.to = 0.0;
        if self.finding {
            self.away = if self.hot == Hit::Out { self.away + dt } else { 0.0 };
            if self.away > 0.7 {
                self.finish(cx, true);
            }
        }
        if !self.scroll.rest() {
            self.point(cx);
            self.bar.x = 1.0;
        }
        mv |= self.bar.step(dt, 3.0);
        if self.fall.is_some() {
            self.falling(cx, dt);
            roam = true;
        }
        if self.home > 0.0 {
            self.home -= dt;
            roam = true;
        }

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
            mv |= c.x.step(dt, 24.0) | c.y.step(dt, 24.0) | c.w.step(dt, 24.0) | c.hov.step(dt, 30.0);
        }
        if let Some(c) = self.chips.get(cx.cfg.d.tab) {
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
            if !s.t.step(dt, 15.0) {
                self.swap = None;
            }
        }

        // the icon in hand: others make room, or one of them takes it in
        if self.aim.live {
            if let Grab::Item { key, live: true, .. } = &self.grab {
                let key = key.clone();
                mv = true;
                self.aim.t += dt;
                // held near an end it goes on scrolling
                let (b, m) = (self.body(cx), self.slack(cx));
                let (at, len) = if self.side { (self.mx - b.x, b.w) } else { (self.my - b.y, b.h) };
                let go = if at < 16.0 {
                    -1.0
                } else if at > len - 16.0 {
                    1.0
                } else {
                    0.0
                };
                if m > 0.0 && go != 0.0 {
                    self.scroll.to = (self.scroll.to + go * dt * 420.0).clamp(0.0, m);
                    self.aim_at(cx, &key);
                }
                if self.aim.onto.is_some() {
                    self.aim.ready |= self.aim.t > 0.28;
                } else if self.aim.t > 0.07 {
                    self.aim.t = 0.0;
                    self.reorder(cx, &key, self.aim.to);
                }
            }
        }

        // icons
        if let Some(o) = &mut self.open {
            roam |= o.t.step(dt, if o.t.to > 0.5 { 19.0 } else { 24.0 });
            if o.t.to < 0.5 && o.t.rest() {
                self.open = None;
            }
        }
        let b = self.body(cx);
        let (o, oz) = (self.off(self.scroll.x), self.off(self.scroll.to));
        let pan = self.open.as_ref().map(|o| self.panel(cx, &o.key).0);
        let picked = if self.query.is_empty() { None } else { self.view(cx).get(self.pick).cloned() };
        let (drop, onto) = (self.drop.clone(), self.aim.onto.clone().filter(|_| self.aim.ready));
        let speed = if self.home > 0.0 { 8.0 } else { 20.0 };
        for (k, it) in self.its.iter_mut() {
            it.sel.to = self.sel.contains(k) as u8 as f32;
            mv |= it.sel.step(dt, 28.0);
            if let Grab::Item { key, ox, oy, live: true, .. } = &self.grab {
                if key == k {
                    let (x0, y0) = match pan {
                        Some(a) if cx.cfg.d.home(k).is_some() => (a.x, a.y),
                        _ => (b.x - o.0, b.y - o.1),
                    };
                    (it.x.x, it.y.x) = (self.mx - x0 - ox, self.my - y0 - oy);
                    (it.x.v, it.y.v) = (0.0, 0.0);
                    it.press.to = 0.0;
                    it.press.step(dt, 24.0);
                    mv = true;
                    continue;
                }
            }
            let on = matches!(&hot, Hit::Item(h) | Hit::Kid(h) | Hit::Small(h) if h == k) && !matches!(self.grab, Grab::Item { live: true, .. });
            let onto = onto.as_ref() == Some(k);
            it.hov.to = if self.finding { picked.as_ref() == Some(k) } else { on || onto || drop.as_ref() == Some(k) } as u8 as f32;
            if onto {
                it.press.to = -1.4;
            } else if it.press.to < 0.0 {
                it.press.to = 0.0;
            }
            mv |= it.x.step(dt, speed) | it.hov.step(dt, 30.0) | it.press.bounce(dt, 34.0, 0.7) | it.rot.step(dt, 9.0) | it.join.step(dt, 15.0) | it.hide.step(dt, 30.0);
            mv |= match intro {
                Some(Intro { kind: 5, .. }) => it.y.bounce(dt, 13.0, 0.6),
                _ => it.y.step(dt, speed),
            };
            mv |= if intro.is_some_and(|i| matches!(i.kind, 0 | 3 | 4)) { it.a.bounce(dt, 17.0, 0.62) } else { it.a.step(dt, 20.0) };
        }
        self.its.retain(|_, i| !i.gone || i.a.x > 0.01);
        let its = &mut self.its;
        self.left.retain(|k| {
            let Some(i) = its.get_mut(k) else { return false };
            if i.hide.x > 0.99 {
                i.hide.set(0.0);
                return false;
            }
            true
        });

        self.mode.to = cx.picking as u8 as f32;
        let n = self.sel.len();
        if n > 0 {
            self.said = format!("{n} item{} selected", if n == 1 { "" } else { "s" });
        }
        self.count.to = (n > 0) as u8 as f32;
        if n > 0 && !self.tucked() {
            self.outside.to = !self.tally(cx).2 as u8 as f32;
        }
        if self.count.x < 0.01 {
            self.outside.set(self.outside.to);
        }
        mv |= self.mode.step(dt, 24.0) | self.count.step(dt, 24.0) | self.outside.step(dt, 20.0);
        self.mark.to = self.picked as u8 as f32;
        mv |= self.mark.step(dt, 28.0);

        // the name of an icon, or the field to rename it
        let over = match (&self.edit, &hot) {
            (Some((What::Item(k), e)), _) => Some((k.clone(), e.text(), true)),
            (None, Hit::Item(k)) if self.open.as_ref().is_some_and(|o| o.key == *k) => None,
            (None, Hit::Item(k) | Hit::Kid(k)) if cx.cfg.tips && !cx.cfg.labels() && matches!(self.grab, Grab::No) && self.fall.is_none() && self.scroll.rest() => {
                self.its.get(k).map(|i| (k.clone(), i.name.clone(), false))
            }
            (Some((What::Find, _)), _) if cx.cfg.tips && !cx.cfg.labels() && self.scroll.rest() => {
                picked.and_then(|k| Some((k.clone(), self.its.get(&k)?.name.clone(), false)))
            }
            _ => None,
        };
        self.hot_t += dt;
        let mut show = false;
        if let Some((k, t, ed)) = over.filter(|o| self.its.contains_key(&o.0)) {
            if ed || self.finding || self.hot_t > 0.35 || self.tip.x > 0.2 {
                let it = &self.its[&k];
                let w = (cx.g.width(&t, 13.0, 400) + 24.0).clamp(if ed { 120.0 } else { 0.0 }, 420.0).ceil();
                let half = cx.cfg.icon / 2.0 + 10.0;
                let (x, mid) = match pan {
                    Some(a) if cx.cfg.d.home(&k).is_some() => (a.x + it.x.to, a.y + it.y.to),
                    _ => (b.x + it.x.to - oz.0, b.y + it.y.to - oz.1),
                };
                let a = self.area();
                // below while searching, above are the tabs
                let low = self.finding && mid + half + 34.0 < a.bottom();
                let y = if mid - half - 34.0 > a.y && !low { mid - half - 32.0 } else { mid + half + 2.0 };
                let q = &mut self.tip_at;
                (q.0.to, q.1.to, q.2.to) = (x.min(a.right() - w / 2.0 - 4.0).max(a.x + w / 2.0 + 4.0), (y * self.s).round() / self.s, w);
                if self.tip.x < 0.05 {
                    q.0.set(q.0.to);
                    q.2.set(w);
                    q.1 = Sp { x: q.1.to + 6.0, ..q.1 };
                    self.tip_mix.set(1.0);
                    self.tip_text = t;
                } else if t != self.tip_text {
                    if !ed {
                        self.tip_mix = Sp { x: 0.0, v: 0.0, to: 1.0 };
                    }
                    self.tip_was = std::mem::replace(&mut self.tip_text, t);
                }
                show = true;
            } else {
                mv = true;
            }
        }
        self.tip.to = show as u8 as f32;
        mv |= self.tip.step(dt, 26.0) | self.tip_mix.step(dt, 30.0);
        mv |= self.tip_at.0.step(dt, 26.0) | self.tip_at.1.step(dt, 26.0) | self.tip_at.2.step(dt, 26.0);
        mv |= self.edit.is_some();

        self.shade = cx.cfg.shadow > 0.0;
        roam |= matches!(self.grab, Grab::Item { live: true, .. });
        self.region(cx, roam, pan);
        mv |= self.paint(cx, dt);
        if self.vis.to == 0.0 && self.vis.rest() {
            unsafe {
                crate::LEAVING.set(true);
                let _ = ShowWindow(self.surf.h, SW_HIDE);
                crate::LEAVING.set(false);
            }
        }
        mv | roam
    }

    // the window covers the whole desktop, but only this part of it is there for the mouse.
    // Windows takes a moment to change it, so it's done when the mouse comes in, not while something glides
    fn region(&mut self, cx: &Cx, roam: bool, pan: Option<R>) {
        let all = r(0.0, 0.0, self.surf.w as f32 / self.s, self.surf.ht as f32 / self.s);
        let big = self.fall.is_some() || self.home > 0.0;
        let root = self.grip(cx) > 0.001;
        let part = self.t() < 1.0 || root;
        let mut a = if part { self.shape(cx) } else { self.rect() }.grow(if self.shade { SHADOW } else { 9.0 });
        if part {
            a = a.join(&self.reach(cx).grow(if self.shade { SHADOW } else { 0.0 } + if cx.cfg.d.mini_mode == EXT { self.ext(cx)[3] } else { 0.0 }));
        }
        if root {
            a = a.grow(self.ext(cx)[3] * GROWN);
        }
        if self.mark.x > 0.01 || self.mark.to > 0.0 {
            a = a.grow(12.0);
        }
        if self.count.x > 0.01 || self.count.to > 0.0 {
            a = a.join(&self.tally(cx).1.grow(2.0));
        }
        if self.hot != Hit::Out || self.tip.x > 0.01 {
            let d = self.aimed();
            a = a.join(&r(d.x - 90.0, d.y - 40.0 - SHADOW, d.w + 180.0, d.h + 40.0 + SHADOW));
        }
        if self.tip.x > 0.01 || self.tip.to > 0.0 {
            a = a.join(&self.tip_box().grow(SHADOW));
        }
        if let Some(p) = pan {
            a = a.join(&p.grow(SHADOW));
        }
        let (o, wide) = self.rgn;
        let holds = o.x <= a.x && o.y <= a.y && o.right() >= a.right() && o.bottom() >= a.bottom();
        let ok = if big {
            wide && o == all
        } else if roam || self.tip.x > 0.01 {
            holds
        } else {
            !wide && o == a
        };
        if ok {
            return;
        }
        // some room to move in, so it isn't set again for each frame
        let a = if big {
            all
        } else if roam {
            a.join(&self.aimed()).grow(140.0)
        } else {
            a
        };
        self.rgn = (a, roam || big);
        let s = self.s;
        unsafe {
            let g = CreateRectRgn((a.x * s).floor() as i32, (a.y * s).floor() as i32, (a.right() * s).ceil() as i32, (a.bottom() * s).ceil() as i32);
            SetWindowRgn(self.surf.h, Some(g), false);
        }
    }

    // an icon, or a group's tile with the small ones in it, around a point
    #[allow(clippy::too_many_arguments)]
    fn pic(&self, cx: &mut Cx, k: &str, x: f32, y: f32, z: f32, a: f32, rot: f32, p: &Pal) {
        let g = cx.g.clone();
        if rot != 0.0 {
            g.spin(rot, x, y);
        }
        let b = r(x - z / 2.0, y - z / 2.0, z, z);
        if gid(k).is_some() {
            let c = if cx.cfg.acc_on { alpha(p.acc, 0.22) } else { alpha(p.text, 0.11) };
            g.fill(b, z * 0.24, alpha(c, a));
            g.stroke(b.grow(-0.5), z * 0.24, alpha(p.text, 0.13 * a), 1.0);
            if !self.open.as_ref().is_some_and(|o| o.key == k) {
                let kids = self.kids(cx, k);
                let (body, n, o) = (self.body(cx), self.unit(cx), self.off(self.scroll.x));
                for (i, q) in kids.iter().enumerate() {
                    let t = self.its[q].join.x.clamp(0.0, 1.0);
                    if i >= 9 && t >= 1.0 {
                        continue;
                    }
                    let (dx, dy, m) = self.slot(i.min(8), kids.len(), z);
                    let it = &self.its[q];
                    let (fx, fy) = (body.x + it.x.x - o.0, body.y + it.y.x - o.1);
                    let last = if i >= 9 { 1.0 - t } else { 1.0 };
                    self.pic(cx, q, mix(fx, x + dx, t), mix(fy, y + dy, t), mix(n, m, t), a * last * it.a.x.clamp(0.0, 1.0), 0.0, p);
                }
            }
        } else if let Some(pic) = cx.icon(k, (cx.cfg.icon * self.s).round() as u32) {
            g.bmp(&pic, b, a);
        }
        if rot != 0.0 {
            g.xf0();
        }
    }

    // o: where its own coordinates start; from: its place and size in the button of a minidock that isn't all open
    #[allow(clippy::too_many_arguments)]
    fn icon(&self, cx: &mut Cx, k: &str, o: (f32, f32), dx: f32, op: f32, p: &Pal, lifted: bool, from: Option<(f32, f32, f32)>) {
        let Some(it) = self.its.get(k) else { return };
        let (n, lab) = (self.unit(cx), cx.cfg.labels());
        // the others that go along with the one in hand
        let left = matches!(&self.grab, Grab::Item { key, live: true, .. } if key != k && self.sel.contains(key) && self.sel.contains(k));
        let a = it.a.x.clamp(0.0, 1.0) * op * if left { 0.35 } else { 1.0 };
        if a < 0.01 {
            return;
        }
        let (x, y) = (o.0 + it.x.x + dx, o.1 + it.y.x);
        let iy = if lab { y - self.px(LABEL / 2.0) } else { y };
        let t = if from.is_some() { self.t() } else { 1.0 };
        let (x, iy, n) = from.map_or((x, iy, n), |f| (mix(f.0, x, t), mix(f.1, iy, t), mix(f.2, n, t)));
        let g = cx.g.clone();
        let h = it.hov.x;
        let hw = n / 2.0 + 7.0;
        let q = r(x - hw, iy - hw, hw * 2.0, hw * 2.0 + if lab { LABEL } else { 0.0 });
        let q = if lab { r(x - hw.max(38.0), q.y, hw.max(38.0) * 2.0, q.h) } else { q };
        let rad = (cx.cfg.radius - cx.cfg.pad).clamp(6.0, 16.0);
        if h > 0.01 && !lifted {
            let c = if cx.cfg.acc_on { alpha(p.acc, 0.24) } else { p.hover };
            g.fill(q.grow((h - 1.0) * 4.0), rad, alpha(c, h * a * t));
        }
        let on = it.sel.x.clamp(0.0, 1.0);
        if on > 0.01 && !lifted {
            let b = q.grow((on - 1.0) * 4.0);
            g.fill(b, rad, alpha(p.sel, on * a * t));
            g.stroke(b.grow(-0.5), rad, alpha(p.acc, 0.45 * on * a * t), 1.0);
        }
        let k1 = (0.55 + 0.45 * it.a.x) * (1.0 + (0.05 + 0.1 * (1.0 - t)) * h - 0.1 * it.press.x) * if lifted { 1.1 } else { 1.0 };
        self.pic(cx, k, x, iy, n * k1, a, it.rot.x, p);
        let md = self.mode.x.clamp(0.0, 1.0) * a * t;
        if md > 0.01 && !lifted {
            // a circle to tick, dark behind a light line so it's there on any icon
            let z = (n * 0.34).clamp(14.0, 19.0).round();
            let b = r(q.right() - z + 2.0, q.y - 2.0, z, z);
            g.fill(b, z / 2.0, [0.0, 0.0, 0.0, 0.3 * md * (1.0 - on)]);
            g.stroke(b.grow(-0.75), z / 2.0, [1.0, 1.0, 1.0, 0.85 * md * (1.0 - on)], 1.5);
            let c = b.grow((on - 1.0) * z * 0.3);
            g.fill(c, c.w / 2.0, alpha(p.acc, on * md / 0.92));
            g.glyph("\u{E73E}", c, z * 0.56, alpha(p.on_acc, on * md));
        }
        if lab {
            let w = self.cell(cx).0.max(76.0) - 6.0;
            let renaming = matches!(&self.edit, Some((What::Item(e), _)) if e == k);
            if !renaming {
                let q = r(x - w / 2.0, iy + n / 2.0 + 3.0, w, LABEL);
                g.text(&it.name, q, 12.0, 400, alpha(p.text, a * ((t - 0.5) / 0.5).clamp(0.0, 1.0).powi(2)), Al::M);
            }
        }
    }

    // true while its text is still changing color
    fn paint(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let s = self.s;
        let g = cx.g.clone();
        if self.surf.begin(&g, s).is_err() {
            return false;
        }
        let v = self.vis.x.clamp(0.0, 1.0);
        let c = cx.cfg.clone();
        let d = self.rect();
        let lum = cx.wall.as_ref().map_or(0.2, |w| w.lum);
        let (p, mut inking) = self.ink.pal(&c, lum, 0.0, dt);
        self.sun.to = (lum > 0.5) as u8 as f32;
        inking |= self.sun.step(dt, 16.0);
        let look = Look { line: c.line(), ..c.dressed() };
        // what comes up over the dock can be plainer than the dock
        let easy = c.calm();
        let calm = look.clone();
        let thick = if c.plain || cx.wall.is_none() { 0.7 } else { 0.0 };
        // a new wallpaper fades in over the one before it
        let glass = |cx: &Cx, surf: &Surf, (mode, look): (usize, &Look), a: R, rad: f32, min: f32, fade: f32, shadow: f32, bump: Option<(R, f32, f32)>| {
            let new = cx.wall.as_ref().map(|w| (w, 0.0, 0.0));
            match cx.wall_was.as_ref().filter(|_| cx.wall_t < 1.0) {
                Some(w) => {
                    g.glass2(surf, a, rad, mode, look, min, Some((w, 0.0, 0.0)), fade, shadow, bump);
                    g.glass2(surf, a, rad, mode, look, min, new, fade * cx.wall_t, 0.0, bump);
                }
                _ => g.glass2(surf, a, rad, mode, look, min, new, fade, shadow, bump),
            }
        };
        // while it comes in it's a round piece, and its corners settle as it opens
        let round = match self.intro {
            Some(Intro { kind: 0, open, .. }) => {
                let t = if open { ((d.w - self.small) / (self.w.to - self.small).max(1.0)).clamp(0.0, 1.0) } else { 0.0 };
                mix(d.w.min(d.h) / 2.0, c.radius, t)
            }
            _ => c.radius,
        };
        let plate = self.plate(cx);
        let up = plate.y - d.y;
        // a minidock on its way: how far, the background it has now, and how much of the rest is there
        let (t, cur) = (self.t(), self.shape(cx));
        let late = ((t - 0.55) / 0.45).clamp(0.0, 1.0).powi(2);
        // from its left, its middle and its right
        // what goes on behind the edge of the screen doesn't count
        let inner = cur.blend(&self.button().blend(&plate, t), self.grip(cx));
        let shift = ([inner.x - plate.x, inner.mid().0 - plate.mid().0, inner.right() - plate.right()], inner.y - plate.y);
        let side = mix(shift.0[0], shift.0[2], self.name_x.x);
        let round = if t < 1.0 {
            // as long as the dock already, it keeps its corners instead of getting rounder on the way
            let q = if self.same(cx) { self.button() } else { cur };
            let z = q.w.min(q.h);
            let own = mix(mix(z * 0.24, z / 2.0, self.isle.x.clamp(0.0, 1.0)), self.ext(cx)[2], self.brim.x.clamp(0.0, 1.0));
            mix(own, round, t)
        } else {
            round
        };
        let back = self.back(cx);
        let bump = (back == BUMP && up * late > 0.02).then(|| {
            // it reaches down into the background, so the two are one piece
            let q = self.title_box(cx);
            let k = c.name_round.min(self.cap(cx));
            let up = up * late;
            // past the round corner too: at the very side the two share one straight edge
            (r(q.x + side, cur.y - up, q.w, up + (k + round.max(14.0)).min(cur.h)), mix(k.max(round), k, (up / self.cap_now(cx).max(1.0)).clamp(0.0, 1.0)), up.min(12.0))
        });
        g.cut.set(self.hidden(cx, &cur));
        g.hang.set(self.hang(cx));
        glass(cx, &self.surf, (c.mode, &look), cur, round, 0.0, v, c.shadow, bump);
        g.cut.set(None);
        g.hang.set(None);
        // without a background only the wallpaper is behind the name
        let bare = back != FULL && back != BUMP;
        let sun = if bare && self.title.x > 0.01 { self.sun.x.clamp(0.0, 1.0) } else { 0.0 };

        let mut edit = self.edit.take();
        let body = self.body(cx);
        let off = self.off(self.scroll.x);
        let org = (body.x - off.0, body.y - off.1);
        let lift = match &self.grab {
            Grab::Item { key, live: true, .. } => Some(key.clone()),
            _ => None,
        };
        let surf = &self.surf;
        let loose = self.home > 0.0;
        surf.pen(&g, || {
            let keys = self.view(cx);
            // the pieces before and after the grid stay clear of the icons that scroll by
            let over = if self.scroll.x > 0.5 { 0.0 } else { 6.0 };
            let under = if self.slack(cx) > self.scroll.x + 0.5 { 0.0 } else { 8.0 };
            let small = self.seat();
            if t < 1.0 {
                g.fill(cur, round, alpha(p.hover, self.glow.x.clamp(0.0, 1.0) * (1.0 - self.brim.x.clamp(0.0, 1.0)) * (1.0 - t) * v));
                if keys.is_empty() {
                    g.glyph("\u{E8A9}", small, (small.w.min(small.h) * 0.4).round(), alpha(p.sub, (1.0 - t).powi(3) * v));
                }
            }
            g.clip(if loose {
                r(0.0, 0.0, 99999.0, 99999.0)
            } else {
                let all = if self.side { r(d.x + 2.0, body.y - 6.0, d.w - 4.0, body.h + 14.0) } else { r(d.x, body.y - over, d.w, body.h + over + under) };
                if t < 1.0 {
                    cur
                } else {
                    all
                }
            });
            if self.fall.is_none() {
                let mut dx = 0.0;
                let mut op = v;
                if let Some(w) = &self.swap {
                    let t = w.t.x;
                    for k in &w.old {
                        self.icon(cx, k, org, -w.dir * t * body.w * 0.55, v * (1.0 - t * 1.6).max(0.0), &p, false, None);
                    }
                    dx = w.dir * (1.0 - t) * body.w * 0.55;
                    op = v * t;
                }
                let (half, n) = (self.cell(cx).0.max(self.cell(cx).1), self.unit(cx) / 2.0);
                for (i, k) in keys.iter().enumerate().filter(|k| Some(k.1) != lift.as_ref()) {
                    let (x, y) = (self.its[k].x.x - off.0, self.its[k].y.x - off.1);
                    if t < 1.0 {
                        let (sx, sy, m, on) = self.perch(small, i, keys.len());
                        let seen = self.seen(x, y, body, n);
                        // one that's out of sight in the dock is gone before it gets to the side
                        let a = if on > 0.0 { mix(on, seen, if seen < on { (t * 3.0).min(1.0) } else { t }) } else { seen * t * t };
                        self.icon(cx, k, org, dx, op * a * (1.0 - self.its[k].hide.x), &p, false, Some((sx, sy, m)));
                        continue;
                    }
                    if loose {
                        // only what will be in sight when everything is back
                        let i = &self.its[k];
                        if self.seen(i.x.to - off.0, i.y.to - off.1, body, n) > 0.5 {
                            self.icon(cx, k, org, dx, op, &p, false, None);
                        }
                    } else if y > -half && y < body.h + half && x > -half && x < body.w + half {
                        self.icon(cx, k, org, dx, op * self.seen(x, y, body, n) * (1.0 - self.its[k].hide.x), &p, false, None);
                    }
                }
                for k in self.left.iter().filter(|k| !keys.contains(k)) {
                    let i = &self.its[k];
                    let a = self.seen(i.x.x - off.0, i.y.x - off.1, body, n) * (1.0 - i.hide.x);
                    self.icon(cx, k, org, 0.0, v * a * late, &p, false, None);
                }
                for k in self.its.iter().filter(|i| i.1.gone && i.1.join.to < 0.5).map(|i| i.0.clone()).collect::<Vec<_>>() {
                    self.icon(cx, &k, org, 0.0, v * late, &p, false, None);
                }
            }
            if keys.is_empty() && self.intro.is_none() && self.swap.is_none() {
                g.text(if self.query.is_empty() { "Drop Something Here" } else { "Nothing Found" }, body, 13.0, 400, alpha(p.faint, v * late), Al::M);
            }
            let m = self.slack(cx);
            if m > 0.0 && self.bar.x > 0.01 {
                // clear of the round corners
                let cut = if self.side { round * 0.8 - (body.x - d.x) } else { round * 0.8 - (d.bottom() - body.bottom()) }.max(0.0);
                let up = if self.side { cut } else { (round * 0.8 - (body.y - d.y)).max(0.0) };
                let all = if self.side { body.w } else { body.h };
                let len = (all - cut - up).max(30.0);
                let k = (len * all / (all + m)).max(24.0);
                let at = up + (len - k) * (self.scroll.x / m).clamp(0.0, 1.0);
                let q = if self.side { r(body.x + at, d.bottom() - self.foot.x - self.base.x - 7.0, k, 3.0) } else { r(d.right() - 7.0, body.y + at, 3.0, k) };
                g.fill(q, 2.0, alpha(if c.acc_on { p.acc } else { p.faint }, self.bar.x.min(1.0) * v * late));
            }
            g.unclip();

            g.clip(if t < 1.0 { r(cur.x, cur.y - up, cur.w, cur.h + up) } else { d });
            if t < 1.0 {
                g.xf(side, shift.1 + if back == BUMP { up * (1.0 - late) } else { 0.0 }, 1.0, 0.0, 0.0);
            }
            let whole = v;
            let v = v * late;
            if self.title.x > 0.01 {
                let k = self.title.x.min(1.0) * v;
                let q = self.title_spot(cx);
                let ink = if bare { tone(sun, p.text) } else { p.text };
                let p = Pal { text: ink, ..p };
                let h = c.name_size + 18.0;
                let q = r(q.x, q.mid().1 - h / 2.0, q.w, h);
                match &mut edit {
                    Some((What::Title, e)) => e.draw(&g, q, Al::M, &p, dt),
                    _ => {
                        let q = r(q.x, q.y - (1.0 - self.title.x) * 8.0, q.w, q.h);
                        if bare {
                            g.text(&c.d.title, r(q.x, q.y + 1.0, q.w, q.h), c.name_size, 600, [0.0, 0.0, 0.0, 0.45 * k * (1.0 - sun)], Al::M);
                        }
                        g.text(&c.d.title, q, c.name_size, 600, alpha(p.text, k), Al::M);
                    }
                }
            }
            if t < 1.0 {
                g.xf(shift.0[0], shift.1, 1.0, 0.0, 0.0);
            }
            if self.tabs.x > 0.01 && !self.chips.is_empty() {
                let k = self.tabs.x.min(1.0) * v;
                let q0 = self.chip_box(cx, 0);
                let (bx, by) = (q0.x - self.chips[0].x.x, q0.y - self.chips[0].y.x);
                let pill = r(bx + self.pill.0.x, by + self.pill.1.x, self.pill.2.x, q0.h);
                let tk = c.tab_k;
                g.fill(pill, 9.0 * tk, alpha(if c.acc_on { p.acc } else { p.sel }, k));
                for i in 0..self.chips.len().min(c.d.tabs.len()) {
                    let q = self.chip_box(cx, i);
                    // how much of the pill is over this tab decides the colour of its text
                    let on = ((q.right().min(pill.right()) - q.x.max(pill.x)) / q.w.max(1.0)).clamp(0.0, 1.0) * (1.0 - ((pill.y - q.y).abs() / q.h).min(1.0));
                    g.fill(q, 9.0 * tk, alpha(p.hover, self.chips[i].hov.x * k * (1.0 - on)));
                    let ink = p.text;
                    let to = if c.acc_on { p.on_acc } else { ink };
                    let t = [0, 1, 2, 3].map(|j| mix(if j < 3 { ink[j] } else { p.sub[3] }, to[j], on));
                    let e = r(q.x + 8.0 * tk, q.y, q.w - 16.0 * tk, q.h);
                    match &mut edit {
                        Some((What::Chip(j), f)) if *j == i => f.draw(&g, e, Al::M, &Pal { text: t, acc: t, ..p }, dt),
                        _ if self.chips[i].w.rest() => g.text(&c.d.tabs[i].name, e, 13.0 * tk, 600, alpha(t, k), Al::M),
                        _ => {
                            g.clip(q);
                            g.whole(&c.d.tabs[i].name, e, 13.0 * tk, 600, alpha(t, k), Al::M);
                            g.unclip();
                        }
                    }
                }
            }
            if self.foot.x > 0.3 {
                let k = (self.foot.x / self.foot_h).clamp(0.0, 1.0).powi(2) * v;
                let q = self.find_box(cx);
                g.fill(q, 9.0, alpha(p.sel, k));
                g.glyph("\u{E721}", r(q.x + 4.0, q.y, 26.0, q.h), 12.0, alpha(p.sub, k));
                let ink = p.text;
                let t = r(q.x + 34.0, q.y, q.w - 44.0, q.h);
                match &mut edit {
                    Some((What::Find, e)) => e.draw(&g, t, Al::L, &Pal { text: alpha(ink, k), ..p }, dt),
                    _ => g.text(&self.asked, t, 13.5, 400, alpha(ink, k), Al::L),
                }
            }
            g.xf0();
            g.unclip();

            if self.count.x > 0.01 && late > 0.01 {
                let (a, b, _) = self.tally(cx);
                let (k, o) = (self.count.x.clamp(0.0, 1.0) * v, self.outside.x.clamp(0.0, 1.0));
                g.text(&self.said, a, 11.5, 600, alpha(p.sub, k * (1.0 - o)), Al::M);
                // only the wallpaper is behind it there
                let sun = self.sun.x.clamp(0.0, 1.0);
                g.text(&self.said, r(b.x, b.y + 1.0, b.w, b.h), 11.5, 600, [0.0, 0.0, 0.0, 0.45 * k * o * (1.0 - sun)], Al::M);
                g.text(&self.said, b, 11.5, 600, alpha(tone(sun, p.text), k * o), Al::M);
            }
            if self.mark.x > 0.01 {
                // around the name too
                let a = if t < 0.5 { self.button() } else { bump.map_or(cur, |b| cur.join(&b.0)) };
                let (k, c) = (self.mark.x.clamp(0.0, 1.0) * whole, hex(cx.cfg.hue(), 1.0));
                let a = a.grow(5.0 + (1.0 - k) * 4.0);
                g.fill(a, round + 5.0, alpha(c, 0.14 * k));
                g.stroke(a, round + 5.0, alpha(c, 0.95 * k), 2.0);
            }

            if let Some(f) = &self.fall {
                let n = self.unit(cx);
                for q in &f.all {
                    let a = self.its.get(&q.key).map_or(0.0, |i| i.a.x.clamp(0.0, 1.0));
                    self.pic(cx, &q.key, q.x, q.y, n, a * v, q.a, &p);
                }
            }
        });

        // an open group
        if let Some((key, t)) = self.open.as_ref().map(|o| (o.key.clone(), o.t.x.clamp(0.0, 1.0))) {
            let full = self.panel(cx, &key).0;
            let n = self.unit(cx);
            let (tx, ty) = self.its.get(&key).map_or(full.mid(), |i| (org.0 + i.x.x, org.1 + i.y.x - if c.labels() { LABEL / 2.0 } else { 0.0 }));
            let cur = r(mix(tx - n / 2.0, full.x, t), mix(ty - n / 2.0, full.y, t), mix(n, full.w, t), mix(n, full.h, t));
            let shown = (t * 5.0).min(1.0) * v;
            glass(cx, surf, (easy.mode, &calm), cur, mix(n * 0.24, easy.radius.clamp(12.0, 22.0), t), thick, shown, c.shadow.max(0.3) * t, None);
            let (p, mv) = self.group_ink.pal(&easy, lum, thick, dt);
            inking |= mv;
            surf.pen(&g, || {
                let q = r(cur.x + 14.0, cur.y + 4.0, cur.w - 28.0, NAME);
                match &mut edit {
                    Some((What::Group(_), e)) => e.draw(&g, q, Al::M, &p, dt),
                    _ => {
                        g.clip(cur);
                        g.whole(&c.d.group(&key).map_or(String::new(), |g| g.name.clone()), q, 14.0, 600, alpha(p.text, t * t * v), Al::M);
                        g.unclip();
                    }
                }
                let kids = self.kids(cx, &key);
                for (i, k) in kids.iter().enumerate().filter(|k| Some(k.1) != lift.as_ref()) {
                    let it = &self.its[k];
                    let (dx, dy, m) = self.slot(i.min(8), kids.len(), n);
                    if t >= 1.0 {
                        self.icon(cx, k, (full.x, full.y), 0.0, v, &p, false, None);
                    } else {
                        let up = if c.labels() { LABEL / 2.0 } else { 0.0 };
                        let (x, y) = (mix(tx + dx, full.x + it.x.x, t), mix(ty + dy, full.y + it.y.x - up, t));
                        let a = if i < 9 { 1.0 } else { t };
                        self.pic(cx, k, x, y, mix(m, n, t), a * v, 0.0, &p);
                        if c.labels() {
                            let w = self.cell(cx).0.max(76.0) - 6.0;
                            g.text(&it.name, r(x - w / 2.0, y + n / 2.0 + 3.0, w, LABEL), 12.0, 400, alpha(p.text, t * t * v), Al::M);
                        }
                    }
                }
            });
        }

        let a = self.tip.x.clamp(0.0, 1.0) * v;
        if a > 0.01 {
            let q = self.tip_box();
            // it's too small for all that glass does
            let tip = Look { small: true, refract: calm.refract.min(8.0), depth: calm.depth.min(8.0), disp: 0.0, ..calm.clone() };
            glass(cx, surf, (easy.mode, &tip), q, 10.0, thick, a, 0.22, None);
            let (p, mv) = self.tip_ink.pal(&easy, lum, thick, dt);
            inking |= mv;
            surf.pen(&g, || match &mut edit {
                Some((What::Item(_), e)) => e.draw(&g, r(q.x + 11.0, q.y, q.w - 22.0, q.h), Al::M, &p, dt),
                _ => {
                    let m = self.tip_mix.x.clamp(0.0, 1.0);
                    let e = q.grow(-2.0);
                    g.clip(r(e.x + 4.0, e.y, e.w - 8.0, e.h));
                    if m < 1.0 {
                        g.whole(&self.tip_was, q, 13.0, 400, alpha(p.text, a * (1.0 - m)), Al::M);
                    }
                    let last = self.tip_at.2.to >= 420.0 && self.tip_at.2.rest();
                    if last {
                        g.text(&self.tip_text, r(q.x + 11.0, q.y, q.w - 22.0, q.h), 13.0, 400, alpha(p.text, a * m), Al::M);
                    } else {
                        g.whole(&self.tip_text, q, 13.0, 400, alpha(p.text, a * m), Al::M);
                    }
                    g.unclip();
                }
            });
        }
        if let Some(k) = lift {
            let o = match self.open.as_ref().filter(|_| cx.cfg.d.home(&k).is_some()) {
                Some(o) => {
                    let a = self.panel(cx, &o.key).0;
                    (a.x, a.y)
                }
                _ => org,
            };
            surf.pen(&g, || {
                self.icon(cx, &k, o, 0.0, 0.95, &p, true, None);
                let (n, it) = (self.sel.len(), &self.its[&k]);
                if n > 1 && self.sel.contains(&k) {
                    let (t, h) = (n.to_string(), self.unit(cx) / 2.0);
                    let w = (g.width(&t, 11.5, 600) + 12.0).max(20.0);
                    let b = r(o.0 + it.x.x + h - w * 0.6, o.1 + it.y.x - h - 8.0, w, 20.0);
                    g.fill(b, 10.0, alpha(p.acc, 1.0));
                    g.text(&t, b, 11.5, 600, p.on_acc, Al::M);
                }
            });
        }
        self.edit = edit;
        surf.show();
        // the next one starts with the right color
        if self.open.is_none() {
            self.group_ink = Ink::default();
        }
        if a <= 0.01 {
            self.tip_ink = Ink::default();
        }
        inking
    }

    // which icon is at a point of the screen, for things dragged in from elsewhere
    pub fn under(&self, cx: &Cx, x: i32, y: i32) -> Option<String> {
        match self.at(cx, (x - self.org.0) as f32 / self.s, (y - self.org.1) as f32 / self.s) {
            Hit::Item(k) => Some(k),
            _ => None,
        }
    }
}
