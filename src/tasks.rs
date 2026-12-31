use crate::anim::Sp;
use crate::desk::Msg;
use crate::dock::{self, monitor};
use crate::gfx::*;
use crate::menu::Entry;
use crate::procs::{self, Proc, Snap};
use crate::ui::*;
use crate::win::{Win, BAR};
use crate::{Cmd, Cx};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

const ROW: f32 = 34.0;
const HEAD: f32 = 58.0;
const FOOT: f32 = 48.0;

#[derive(Default, Clone)]
struct Group {
    key: String,
    name: String,
    path: String,
    n: [f32; 4],
    kids: Vec<Proc>,
}

struct Line {
    key: String,
    name: String,
    path: String,
    exe: String,
    n: [f32; 4],
    pids: Vec<u32>,
    kid: bool,
    many: usize,
}

pub struct Tasks {
    pub win: Win,
    on: Arc<AtomicBool>,
    snap: Snap,
    got: bool,
    groups: Vec<Group>,
    open: HashSet<String>,
    sel: Option<String>,
    // -1 by name, else the number's column
    sort: i32,
    down: bool,
    find: String,
    scroll: f32,
    // the scroll as it's drawn
    sy: f32,
    // where it is on the screen and where it goes, in pixels, and where the window was put last
    x: Sp,
    y: Sp,
    last: Option<(i32, i32)>,
    // where it's held
    hand: Option<(f32, f32)>,
    // Windows has it, by one of its edges
    pub sizing: bool,
}

impl Drop for Tasks {
    fn drop(&mut self) {
        self.on.store(false, Relaxed);
    }
}

fn amount(i: usize, v: f32) -> String {
    match i {
        0 | 3 => format!("{v:.1}%"),
        1 if v >= 1024.0 => format!("{:.1} GB", v / 1024.0),
        1 => format!("{v:.0} MB"),
        _ if v < 0.05 => "0 MB/s".into(),
        _ => format!("{v:.1} MB/s"),
    }
}

impl Tasks {
    pub fn new(cx: &Cx, tx: Sender<Msg>) -> Result<Self> {
        let on = Arc::new(AtomicBool::new(true));
        let win = Win::new(cx, crate::TASKS, "Task Manager", 740.0, 580.0)?;
        procs::watch(tx, on.clone(), win.surf.h.0 as isize);
        Ok(Self {
            win,
            on,
            snap: Snap::default(),
            got: false,
            groups: vec![],
            open: HashSet::new(),
            sel: None,
            sort: 1,
            down: true,
            find: String::new(),
            scroll: 0.0,
            sy: 0.0,
            x: Sp::default(),
            y: Sp::default(),
            last: None,
            hand: None,
            sizing: false,
        })
    }

    pub fn take(&mut self, s: Snap) {
        let mut by: HashMap<String, Group> = HashMap::new();
        for p in &s.all {
            let key = if p.path.is_empty() { p.exe.clone() } else { p.path.to_lowercase() };
            let g = by.entry(key.clone()).or_insert_with(|| Group { key, name: p.name.clone(), path: p.path.clone(), ..Default::default() });
            for (a, b) in g.n.iter_mut().zip([p.cpu, p.mem, p.disk, p.gpu]) {
                *a += b;
            }
            g.kids.push(p.clone());
        }
        self.groups = by.into_values().collect();
        self.snap = s;
        self.got = true;
    }

    fn lines(&self) -> Vec<Line> {
        let f = self.find.to_lowercase();
        let mut g: Vec<&Group> = self
            .groups
            .iter()
            .filter(|g| f.is_empty() || g.name.to_lowercase().contains(&f) || g.kids.iter().any(|k| k.exe.to_lowercase().contains(&f) || k.pid.to_string() == f))
            .collect();
        let (s, d) = (self.sort, self.down);
        let name = |a: &str, b: &str| a.to_lowercase().cmp(&b.to_lowercase());
        g.sort_by(|a, b| {
            let o = if s < 0 { name(&a.name, &b.name) } else { a.n[s as usize].total_cmp(&b.n[s as usize]) };
            let o = if d { o.reverse() } else { o };
            o.then(name(&a.name, &b.name)).then(a.key.cmp(&b.key))
        });
        let mut out = vec![];
        for g in g {
            out.push(Line {
                key: g.key.clone(),
                name: g.name.clone(),
                path: g.path.clone(),
                exe: g.kids[0].exe.clone(),
                n: g.n,
                pids: g.kids.iter().map(|k| k.pid).collect(),
                kid: false,
                many: g.kids.len(),
            });
            if g.kids.len() > 1 && self.open.contains(&g.key) {
                let mut k: Vec<&Proc> = g.kids.iter().collect();
                k.sort_by_key(|k| k.pid);
                out.extend(k.iter().map(|k| Line {
                    key: format!("{}|{}", g.key, k.pid),
                    name: format!("{}  {}", k.exe, k.pid),
                    path: k.path.clone(),
                    exe: k.exe.clone(),
                    n: [k.cpu, k.mem, k.disk, k.gpu],
                    pids: vec![k.pid],
                    kid: true,
                    many: 1,
                }));
            }
        }
        out
    }

    // a picture of all that's in it, without the background, and where its rows begin
    pub fn picture(&mut self, cx: &mut Cx) -> (Option<ID2D1Bitmap1>, Vec<f32>) {
        self.win.want = true;
        self.frame(cx, 0.0);
        let (top, end) = (BAR + HEAD + 1.0, self.win.surf.ht as f32 / self.win.s - FOOT);
        let n = self.lines().len();
        let rows = (0..=n).map(|i| top + 4.0 + i as f32 * ROW - self.sy).filter(|y| *y > top + 8.0 && *y < end - 8.0);
        let cuts = [top].into_iter().chain(rows).chain([end]).collect();
        (self.win.pic.take(), cuts)
    }

    // is it on its way with the mouse
    pub fn held(&self) -> bool {
        self.hand.is_some()
    }

    // a process with everything it started
    fn tree(&self, pids: &[u32]) -> Vec<u32> {
        let mut out = pids.to_vec();
        let mut i = 0;
        while i < out.len() {
            for p in &self.snap.all {
                if p.up == out[i] && !out.contains(&p.pid) && !procs::core(&p.exe) {
                    out.push(p.pid);
                }
            }
            i += 1;
        }
        out
    }

    // its place and size on the screen
    pub fn at(&self) -> [i32; 4] {
        let mut a = self.win.at();
        if crate::quiet() {
            a[0] += crate::AWAY;
        }
        a
    }

    // it moves as a dock does: after the mouse, and back when it's partly off the screen
    fn place(&mut self, cx: &mut Cx, dt: f32) -> bool {
        crate::FIXED.set(cx.cfg.locked || !cx.cfg.sizing);
        let at = self.at();
        if self.hand.is_none() && self.last != Some((at[0], at[1])) {
            self.x.set(at[0] as f32);
            self.y.set(at[1] as f32);
        }
        if self.sizing {
            self.last = Some((at[0], at[1]));
            return false;
        }
        if !self.win.ui.down {
            self.hand = None;
        }
        let (s, w, h) = (self.win.s, at[2] as f32, at[3] as f32);
        let (mut x, mut y) = cx.cfg.tasks_back.take().map_or((self.x.to, self.y.to), |b| (b.0 as f32, b.1 as f32));
        let mut on = (x + w / 2.0, y + h / 2.0);
        if let Some((ox, oy)) = self.hand {
            let m = crate::mouse();
            on = (m.x as f32, m.y as f32);
            (x, y) = (on.0 - ox * s, on.1 - oy * s);
        }
        let z = monitor(on.0, on.1, true);
        // what may be outside
        let (ow, oh) = if self.hand.is_some() { (w - 40.0 * s, h - 40.0 * s) } else { (0.0, 0.0) };
        x = x.min(z.right as f32 - w + ow).max(z.left as f32 - ow);
        y = y.min(z.bottom as f32 - h + oh).max(z.top as f32 - oh);
        if cx.cfg.grid_on && self.hand.is_some() {
            let a = dock::work(on.0, on.1);
            let a = r(a.left as f32, a.top as f32, (a.right - a.left) as f32, (a.bottom - a.top) as f32);
            (x, y) = dock::align(a, cx.cfg.grid_n, cx.cfg.margin * s, x, y, w, h);
        }
        if cx.cfg.edge_snap {
            let (a, m) = (dock::work(on.0, on.1), cx.cfg.margin * s);
            let a = r(a.left as f32, a.top as f32, (a.right - a.left) as f32, (a.bottom - a.top) as f32);
            (x, y, _) = dock::nearest(a, m, x, y, w, h);
        }
        // put somewhere else by hand, that's its place now
        if self.hand.is_some() && (x.round(), y.round()) != (self.x.to, self.y.to) {
            cx.cfg.tasks_was = None;
        }
        (self.x.to, self.y.to) = (x.round(), y.round());
        if self.last.is_none() {
            self.x.set(self.x.to);
            self.y.set(self.y.to);
        }
        let k = if self.hand.is_some() { 60.0 } else { 19.0 };
        let mv = self.x.step(dt, k) | self.y.step(dt, k) | self.hand.is_some();
        let to = (self.x.x.round() as i32, self.y.x.round() as i32);
        if to != (at[0], at[1]) {
            self.win.put(to.0, to.1);
        }
        self.last = Some(to);
        let at = [to.0, to.1, at[2], at[3]];
        if !mv && cx.cfg.tasks_at != Some(at) {
            cx.cfg.tasks_at = Some(at);
            cx.dirty = true;
        }
        mv
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let going = !self.win.want && self.place(cx, dt);
        let mut grip = None;
        let g = cx.g.clone();
        let c = cx.cfg.calm_tasks();
        let lines = self.lines();
        let (mut sel, mut sort, mut down, mut find, mut scroll) = (self.sel.clone(), self.sort, self.down, self.find.clone(), self.scroll);
        let mut open = std::mem::take(&mut self.open);
        let (snap, got) = (&self.snap, self.got);
        let mut seen = self.sy;
        let s = self.win.s;
        let mut out = vec![];
        let mut menu: Option<usize> = None;
        let walls = cx.lend();
        let mv = self.win.frame(&g, &c, &walls, dt, |u, p, a| {
            // fewer columns when it's narrow: the graphics card goes first, then the disk
            let cols: &[usize] = if a.w > 620.0 {
                &[0, 1, 2, 3]
            } else if a.w > 520.0 {
                &[0, 1, 2]
            } else {
                &[0, 1]
            };
            let cw = |i: usize| [80.0, 94.0, 98.0, 80.0][i];
            let right = a.right() - 18.0;
            let mut xs = vec![0.0; 4];
            let mut x = right;
            for i in cols.iter().rev() {
                x -= cw(*i);
                xs[*i] = x;
            }
            let names = x;

            let totals = [snap.cpu, snap.mem, snap.disk, snap.gpu];
            let field = r(14.0, a.y + 10.0, (names - 34.0).min(300.0), 34.0);
            u.field(&g, p, id("find"), field, &mut find, "Search");
            for i in cols {
                let b = r(xs[*i], a.y + 4.0, cw(*i), HEAD - 8.0);
                let key = id("col") + *i as u64 * 4;
                if u.click(key, b) {
                    (sort, down) = if sort == *i as i32 { (sort, !down) } else { (*i as i32, true) };
                }
                let o = u.over(b) as u8 as f32;
                let o = u.ease(key, o, 26.0);
                g.fill(b, 9.0, alpha(p.hover, o));
                let v = if *i == 2 { totals[2] } else { u.ease(key ^ 1, totals[*i], 20.0) };
                let t = if *i == 2 { amount(2, v) } else { format!("{v:.0}%") };
                g.text(if got { &t } else { "" }, r(b.x, b.y + 5.0, b.w - 10.0, 22.0), 16.0, 600, p.text, Al::R);
                let on = u.ease(key ^ 2, (sort == *i as i32) as u8 as f32, 24.0);
                let n = ["CPU", "Memory", "Disk", "GPU"][*i];
                g.text(n, r(b.x, b.y + 27.0, b.w - 10.0, 16.0), 11.5, 400, p.sub, Al::R);
                let nw = g.width(n, 11.5, 400);
                g.glyph(
                    if down { "\u{E70D}" } else { "\u{E70E}" },
                    r(b.right() - 10.0 - nw - 17.0, b.y + 28.0, 14.0, 16.0),
                    8.0,
                    alpha(if c.acc_on { p.acc } else { p.text }, on),
                );
            }
            g.fill(r(0.0, a.y + HEAD, a.w, 1.0), 0.0, p.line);

            let v = r(0.0, a.y + HEAD + 1.0, a.w, a.h - HEAD - FOOT - 1.0);
            let tall = lines.len() as f32 * ROW + 8.0;
            let most = (tall - v.h).max(0.0);
            if u.over(v) && u.wheel != 0.0 {
                scroll -= u.wheel * ROW * 3.0;
            }
            let at = sel.as_ref().and_then(|k| lines.iter().position(|l| l.key == *k));
            if u.focus == 0 {
                for k in u.keys.clone() {
                    let to = match k {
                        0x28 => at.map_or(0, |i| i + 1),
                        0x26 => at.map_or(0, |i| i.saturating_sub(1)),
                        0x2e => {
                            if let Some(l) = at.map(|i| &lines[i]).filter(|l| !procs::core(&l.exe)) {
                                out.push(Cmd::Kill(l.pids.clone()));
                            }
                            continue;
                        }
                        0x74 => continue,
                        _ => continue,
                    };
                    if let Some(l) = lines.get(to) {
                        sel = Some(l.key.clone());
                        let y = to as f32 * ROW;
                        scroll = scroll.min(y).max(y + ROW + 8.0 - v.h);
                    }
                }
            }
            scroll = scroll.clamp(0.0, most);
            let sy = u.ease(id("scroll"), scroll, 22.0);
            seen = sy;
            u.area = Some(v);
            g.clip(v);
            for (i, l) in lines.iter().enumerate() {
                let key = id(&l.key);
                let to = 4.0 + i as f32 * ROW;
                let seen = to - sy > -ROW * 2.0 && to - sy < v.h + ROW * 2.0;
                if !seen {
                    // out of sight: nothing to animate or draw
                    u.jump(key, to);
                    continue;
                }
                let y = v.y + u.ease(key, to, 42.0) - sy;
                let there = u.from(key ^ 1, 0.0, 1.0, 40.0);
                let b = r(10.0, y, a.w - 24.0, ROW);
                let chev = r(b.x, y, 28.0, ROW);
                if l.many > 1 && u.click(key ^ 2, chev) {
                    if !open.remove(&l.key) {
                        open.insert(l.key.clone());
                    }
                } else if u.over(b) && (u.hit || u.right) {
                    sel = Some(l.key.clone());
                    if u.right {
                        menu = Some(i);
                    }
                    if u.dbl && l.many > 1 && !chev.has(u.mx, u.my) && !open.remove(&l.key) {
                        open.insert(l.key.clone());
                    }
                }
                let o = u.over(b) as u8 as f32;
                let o = u.ease(key ^ 3, o, 28.0);
                let on = u.ease(key ^ 4, (sel.as_ref() == Some(&l.key)) as u8 as f32, 24.0);
                g.fill(b, 8.0, alpha(p.hover, o * 0.8 * there * (1.0 - on)));
                g.fill(b, 8.0, alpha(p.sel, on * there));
                if l.many > 1 {
                    let t = u.ease(key ^ 5, open.contains(&l.key) as u8 as f32, 20.0);
                    g.glyph("\u{E76C}", chev, 9.0, alpha(p.faint, there * (1.0 - t)));
                    g.glyph("\u{E70D}", chev, 9.0, alpha(p.faint, there * t));
                }
                let mut tx = b.x + 30.0;
                if l.kid {
                    tx += 26.0;
                } else {
                    let k = r(((tx * s).round()) / s, ((y + 8.0) * s).round() / s, 18.0, 18.0);
                    let pic = if l.path.is_empty() { None } else { cx.icon(&l.path, (18.0 * s).round() as u32) };
                    match pic {
                        Some(pic) => g.bmp(&pic, k, there),
                        _ => g.glyph("\u{E9F5}", k, 14.0, alpha(p.faint, there)),
                    }
                    tx += 27.0;
                }
                let room = names - tx - 8.0;
                g.text(&l.name, r(tx, y, room, ROW), 13.0, 400, alpha(if l.kid { p.sub } else { p.text }, there), Al::L);
                if l.many > 1 {
                    let w = g.width(&l.name, 13.0, 400);
                    if w + 40.0 < room {
                        g.text(&l.many.to_string(), r(tx + w + 8.0, y, 40.0, ROW), 11.5, 400, alpha(p.faint, there), Al::L);
                    }
                }
                for i in cols {
                    let n = l.n[*i];
                    let q = r(xs[*i] + 3.0, y + 3.0, cw(*i) - 6.0, ROW - 6.0);
                    // the busier, the stronger its cell is filled
                    let heat = (n / [30.0, (snap.ram * 0.12).max(1.0), 20.0, 40.0][*i]).clamp(0.0, 1.0).sqrt();
                    let heat = u.ease(key ^ (16 + *i as u64), heat, 24.0);
                    g.fill(q, 6.0, alpha(if c.acc_on { p.acc } else { p.text }, heat * 0.24 * there));
                    let ink = if n < 0.05 { p.faint } else { p.text };
                    g.text(&amount(*i, n), r(q.x, y, q.w - 7.0, ROW), 12.5, 400, alpha(ink, there), Al::R);
                }
            }
            if got && lines.is_empty() {
                g.text("Nothing by that name is running", v, 13.0, 400, p.faint, Al::M);
            }
            g.unclip();
            u.area = None;
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                let o = u.over(v) as u8 as f32;
                let o = u.ease(id("bar on"), o, 12.0);
                g.fill(r(a.right() - 8.0, v.y + 3.0 + (v.h - 6.0 - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, alpha(p.faint, o));
            }

            let f = r(0.0, a.bottom() - FOOT, a.w, FOOT);
            g.fill(r(0.0, f.y, f.w, 1.0), 0.0, p.line);
            let t = if got { format!("{} processes", snap.all.len()) } else { "Looking".into() };
            g.text(&t, r(18.0, f.y, 200.0, f.h), 12.5, 400, p.sub, Al::L);
            let l = sel.as_ref().and_then(|k| lines.iter().find(|l| l.key == *k));
            let can = l.is_some_and(|l| !procs::core(&l.exe));
            if u.button(&g, p, id("end"), r(f.right() - 114.0, f.y + 8.0, 100.0, 32.0), "End Task", can) {
                out.push(Cmd::Kill(l.unwrap().pids.clone()));
            }
            // by any empty spot, like a dock
            let rows = r(0.0, v.y, v.w, (tall - 4.0 - sy).min(v.h));
            if u.hit && u.act == 0 && !u.over(field) && !u.over(rows) {
                grip = Some((u.mx, u.my));
            }
        });
        cx.keep(walls);
        if grip.is_some() && !cx.cfg.locked {
            self.hand = grip;
        }
        if let Some(i) = menu {
            let l = &lines[i];
            let e = Entry::new;
            let mut m = vec![];
            if !procs::core(&l.exe) {
                m.push(e("End Task", "\u{E711}", Cmd::Kill(l.pids.clone())).red());
                let t = self.tree(&l.pids);
                if t.len() > l.pids.len() {
                    m.push(e("End Task Tree", "\u{E74D}", Cmd::Kill(t)).red());
                }
            }
            if !l.path.is_empty() {
                m.push(Entry::line());
                m.push(e("Open File Location", "\u{E838}", Cmd::Reveal(l.path.clone())));
                m.push(e("Copy Path", "\u{E8C8}", Cmd::Copy(l.path.clone())));
                m.push(e("Properties", "\u{E946}", Cmd::Props(l.path.clone())));
            }
            m.push(Entry::line());
            m.push(e("Settings", "\u{E713}", Cmd::Settings));
            cx.menu = Some(m);
        }
        (self.sel, self.sort, self.down, self.find, self.scroll, self.open) = (sel, sort, down, find, scroll, open);
        self.sy = seen;
        cx.out.extend(out);
        mv || going || self.hand.is_some()
    }
}
