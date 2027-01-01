use crate::anim::Sp;
use crate::desk::Msg;
use crate::dock::{self, monitor};
use crate::gfx::*;
use crate::menu::Entry;
use crate::morph::{End, Morph};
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
pub const STYLES: [&str; 3] = ["Window", "Floating", "Island"];
const ISLE: usize = 2;
// the small ones: as they come, and the least there is of them
const SMALL: [(f32, f32); 2] = [(300.0, 252.0), (460.0, 60.0)];
const LEAST: [(f32, f32); 2] = [(120.0, 100.0), (110.0, 46.0)];
const LOW: f32 = 28.0;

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
    // how it is now, one of the styles, and whether a small one should be opened into the window
    now: usize,
    pub want: bool,
    // on the way from one to the other, and where that goes
    morph: Option<Morph>,
    next: (usize, [i32; 4]),
    // where the window opened, the small one goes along when it's moved
    from: (i32, i32),
    // where the mouse went down on the small one
    press: Option<(i32, i32)>,
    roll: f32,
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
        let now = cx.cfg.tasks_mode.min(ISLE);
        let (w, h) = if now > 0 { SMALL[now - 1] } else { (740.0, 580.0) };
        crate::TINY.set((now > 0).then(|| LEAST[now.max(1) - 1]));
        let mut win = Win::new(cx, crate::TASKS, "Task Manager", w, h)?;
        win.bare = now > 0;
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
            now,
            want: false,
            morph: None,
            next: (0, [0; 4]),
            from: (0, 0),
            press: None,
            roll: 0.0,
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
        if self.now > 0 {
            return (self.win.pic.take(), vec![]);
        }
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
        if cx.cfg.edge_snap || self.now == ISLE {
            let (a, m) = (dock::work(on.0, on.1), if self.now == ISLE { 8.0 } else { cx.cfg.margin } * s);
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
        if !mv {
            self.store(cx, at);
        }
        mv
    }

    fn store(&self, cx: &mut Cx, at: [i32; 4]) {
        let to = if self.now > 0 { &mut cx.cfg.tasks_mini[self.now - 1] } else { &mut cx.cfg.tasks_at };
        if to.replace(at) != Some(at) {
            cx.dirty = true;
        }
    }
    pub fn keep(&self, cx: &mut Cx) {
        self.store(cx, self.at());
    }

    // --- from the small one to the window and back

    fn round(&self, cx: &Cx, now: usize, h: i32) -> f32 {
        if now == ISLE {
            (h as f32 / self.win.s / 2.0).min(28.0)
        } else {
            cx.cfg.calm_tasks().bend()
        }
    }

    // where it will be
    fn spot(&self, cx: &Cx, to: usize) -> [i32; 4] {
        let (c, s, a) = (&cx.cfg, self.win.s, self.at());
        let (mx, my) = (a[0] + a[2] / 2, a[1] + a[3] / 2);
        let z = dock::work(mx as f32, my as f32);
        let far = (8.0 * s) as i32;
        let fit = |x: i32, y: i32, w: i32, h: i32| [x.min(z.right - far - w).max(z.left + far), y.min(z.bottom - far - h).max(z.top + far), w, h];
        if to == 0 {
            if let Some(b) = c.tasks_at.filter(|_| c.tasks_mode == 0) {
                return b;
            }
            let [_, _, w, h] = c.tasks_at.unwrap_or([0, 0, (740.0 * s) as i32, (580.0 * s) as i32]);
            let (w, h) = (w.min(z.right - z.left - 2 * far), h.min(z.bottom - z.top - 2 * far));
            // away from the nearest corner, or an island's edge
            let one = |p: i32, len: i32, big: i32, lo: i32, hi: i32| {
                if self.now == ISLE && len > a[2].min(a[3]) {
                    p + (len - big) / 2
                } else if p + len / 2 > (lo + hi) / 2 {
                    p + len - big
                } else {
                    p
                }
            };
            return fit(one(a[0], a[2], w, z.left, z.right), one(a[1], a[3], h, z.top, z.bottom), w, h);
        }
        let (w, h) = ((SMALL[to - 1].0 * s) as i32, (SMALL[to - 1].1 * s) as i32);
        let b = match c.tasks_mini[to - 1] {
            // from the window that came out of it
            Some(b) if self.now == 0 && self.from != (0, 0) => fit(b[0] + a[0] - self.from.0, b[1] + a[1] - self.from.1, b[2], b[3]),
            Some(b) => b,
            _ => fit(mx - w / 2, my - h / 2, w, h),
        };
        if to != ISLE {
            return b;
        }
        let area = r(z.left as f32, z.top as f32, (z.right - z.left) as f32, (z.bottom - z.top) as f32);
        let (x, y, _) = dock::nearest(area, 8.0 * s, b[0] as f32, b[1] as f32, b[2] as f32, b[3] as f32);
        [x.round() as i32, y.round() as i32, b[2], b[3]]
    }

    fn turn(&mut self, cx: &mut Cx, to: usize) {
        let (a, b) = (self.at(), self.spot(cx, to));
        if !cx.cfg.plain_tasks && cx.wall.is_some() {
            let pic = self.picture(cx).0;
            let from = End { at: a, rad: self.round(cx, self.now, a[3]), pic };
            let into = End { at: b, rad: self.round(cx, to, b[3]), pic: None };
            match Morph::new(cx, self.win.surf.h, self.win.s, from, into) {
                Ok(m) => self.morph = Some(m),
                Err(e) => crate::log(&format!("morph: {e}")),
            }
        }
        self.next = (to, b);
        if self.morph.is_none() {
            self.shape(cx);
        }
    }
    fn shape(&mut self, cx: &mut Cx) {
        let (to, b) = self.next;
        self.from = if to == 0 && self.now > 0 && cx.cfg.tasks_mode > 0 { (b[0], b[1]) } else { (0, 0) };
        self.now = to;
        crate::TINY.set((to > 0).then(|| LEAST[to.max(1) - 1]));
        self.win.bare = to > 0;
        self.win.rad = (to > 0).then(|| self.round(cx, to, b[3]));
        self.win.size(&cx.g, b);
        self.x.set(b[0] as f32);
        self.y.set(b[1] as f32);
        let at = self.at();
        self.last = Some((at[0], at[1]));
        (self.hand, self.press, self.roll) = (None, None, 0.0);
        self.find.clear();
        self.store(cx, b);
    }
    fn morphing(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let Some(mut m) = self.morph.take() else { return false };
        if m.wait > 0 {
            m.wait -= 1;
            if m.wait == 1 {
                self.win.veil = true;
                self.win.surf.fade(0.0);
            } else if m.wait == 0 {
                self.shape(cx);
                // everything in it has come in already, or it would be empty on the way
                self.win.want = true;
                self.frame(cx, 1.0);
                m.becomes(self.win.pic.take());
            }
        } else if m.end == 0 {
            if !m.step(&cx.g, &cx.cfg.calm_tasks(), cx.wall.as_ref(), dt) {
                self.win.veil = false;
                self.draw(cx, dt);
                m.end = crate::STAY;
            }
        } else {
            self.draw(cx, dt);
            m.end -= 1;
            if m.end == 0 {
                m.close();
                return true;
            }
        }
        self.morph = Some(m);
        true
    }
    pub fn drop_morph(&mut self) {
        if let Some(m) = self.morph.take() {
            self.win.veil = false;
            m.close();
        }
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if self.win.want {
            return self.draw(cx, dt);
        }
        if self.morphing(cx, dt) {
            return true;
        }
        let mode = cx.cfg.tasks_mode.min(ISLE);
        let to = if self.want { 0 } else { mode };
        if to != self.now && !self.sizing && !self.win.ui.down {
            self.turn(cx, to);
            return true;
        }
        self.draw(cx, dt)
    }

    fn draw(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if self.now > 0 {
            return self.small(cx, dt);
        }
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
        let (mut blank, mut shrink) = (false, false);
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
                        0x1b => {
                            shrink = true;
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
            blank = u.right && !u.over(field) && !u.over(rows);
        });
        cx.keep(walls);
        if grip.is_some() && !cx.cfg.locked {
            self.hand = grip;
        }
        if shrink {
            self.want = false;
        }
        if let Some(i) = menu {
            cx.menu = Some(self.about(&lines[i]));
        } else if blank {
            cx.menu = Some(self.styles(cx));
        }
        (self.sel, self.sort, self.down, self.find, self.scroll, self.open) = (sel, sort, down, find, scroll, open);
        self.sy = seen;
        cx.out.extend(out);
        mv || going || self.hand.is_some()
    }

    // the menu of a row, and of any empty spot
    fn about(&self, l: &Line) -> Vec<Entry> {
        let e = Entry::new;
        let mut m = vec![];
        {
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
        }
        m
    }
    fn styles(&self, cx: &Cx) -> Vec<Entry> {
        let e = Entry::new;
        let mut m = vec![];
        if self.now > 0 {
            m.push(e("Open", "\u{E740}", Cmd::TaskOpen));
        }
        m.push(e("Style", "\u{E80A}", Cmd::Nothing).kids(STYLES.iter().enumerate().map(|(i, t)| e(t, "", Cmd::TaskMode(i)).one(i == cx.cfg.tasks_mode)).collect()));
        m.push(Entry::line());
        m.push(e("Settings", "\u{E713}", Cmd::Settings));
        m.push(e("Close", "\u{E711}", Cmd::TaskClose));
        m
    }

    // the small one: what's going on now, and what needs the most of it
    fn small(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let going = !self.win.want && self.place(cx, dt);
        let at = self.at();
        self.win.rad = Some(self.round(cx, self.now, at[3]));
        let (g, c, s) = (cx.g.clone(), cx.cfg.calm_tasks(), self.win.s);
        let lines: Vec<Line> = self.lines().into_iter().filter(|l| !l.kid).collect();
        let (snap, got) = (&self.snap, self.got);
        let (mut sel, mut sort, mut down, mut roll, mut press) = (self.sel.clone(), self.sort, self.down, self.roll, self.press);
        let (mut menu, mut grip, mut open, mut blank) = (None, None, false, false);
        let walls = cx.lend();
        let mv = self.win.frame(&g, &c, &walls, dt, |u, p, a| {
            let slim = a.w < 150.0;
            let strip = !slim && a.h < 100.0;
            let pad = if self.now == ISLE && strip { (a.h * 0.32).clamp(14.0, 24.0) } else { 14.0 };
            let col = sort.max(0) as usize;
            // as many of the four as there's room for
            let n = if slim { (a.h - 12.0) / 46.0 } else { (a.w - 2.0 * pad - if strip { 0.0 } else { 26.0 }) / 70.0 }.floor().clamp(1.0, 4.0) as usize;
            // beside them on a long one: the app that needs the most
            let one = strip && a.w - 2.0 * pad - n as f32 * 78.0 > 140.0;
            let cw = if slim {
                a.w - 2.0 * pad
            } else if one {
                78.0
            } else {
                (a.w - 2.0 * pad - if strip { 0.0 } else { 26.0 }) / n as f32
            };
            let cell = |i: usize| {
                if slim {
                    let ch = (a.h - 12.0) / n as f32;
                    r(pad, 6.0 + i as f32 * ch, cw, ch)
                } else {
                    r(pad + i as f32 * cw, if strip { 0.0 } else { 8.0 }, cw, if strip { a.h } else { 46.0 })
                }
            };
            for i in 0..n {
                let (b, key) = (cell(i), id("little") + i as u64 * 4);
                let v = [snap.cpu, snap.mem, snap.disk, snap.gpu][i];
                let v = if i == 2 { v } else { u.ease(key, v, 20.0) };
                let t = if i == 2 { amount(2, v) } else { format!("{v:.0}%") };
                let on = u.ease(key ^ 1, (!strip && !slim && col == i) as u8 as f32, 24.0);
                let y = b.y + (b.h - 42.0) / 2.0;
                g.text(if got { &t } else { "" }, r(b.x, y, b.w - 8.0, 20.0), 14.5, 600, p.text, Al::L);
                g.text(["CPU", "Memory", "Disk", "GPU"][i], r(b.x, y + 19.0, b.w - 8.0, 14.0), 11.0, 400, mix4(p.sub, p.text, on), Al::L);
                let len = b.w - 12.0;
                let k = u.ease(key ^ 2, (v / 100.0).clamp(0.0, 1.0), 16.0);
                g.fill(r(b.x, y + 36.0, len, 3.0), 1.5, p.field);
                g.fill(r(b.x, y + 36.0, (len * k).max(3.0), 3.0), 1.5, if c.acc_on { p.acc } else { alpha(p.text, 0.75) });
            }
            // on the pixels, or they'd be blurred
            let px = |v: f32| (v * s).round() / s;
            let mut icon = |path: &str, x: f32, y: f32, o: f32| {
                let k = r(px(x), px(y), 16.0, 16.0);
                match if path.is_empty() { None } else { cx.icon(path, (16.0 * s).round() as u32) } {
                    Some(b) => g.bmp(&b, k, o),
                    _ => g.glyph("\u{E9F5}", k, 13.0, alpha(p.faint, o)),
                }
            };
            let v = if slim || strip { r(0.0, a.h, a.w, 0.0) } else { r(0.0, 60.0, a.w, (a.h - 60.0 - 8.0).max(0.0)) };
            if one {
                if let Some(l) = lines.first() {
                    let x = pad + n as f32 * cw + 6.0;
                    let y = (a.h - 34.0) / 2.0;
                    g.fill(r(x - 10.0, y + 2.0, 1.0, 30.0), 0.0, p.line);
                    icon(&l.path, x + 4.0, (a.h - 16.0) / 2.0, 1.0);
                    let w = a.w - pad - x - 28.0;
                    g.text(&l.name, r(x + 28.0, y, w, 18.0), 12.5, 600, p.text, Al::L);
                    g.text(&amount(col, l.n[col]), r(x + 28.0, y + 17.0, w, 16.0), 11.5, 400, p.sub, Al::L);
                }
            }
            // only whole rows, they share what's left over
            let fit = (v.h / LOW).floor().max(1.0);
            let low = (v.h / fit).max(LOW);
            let tall = lines.len() as f32 * low;
            if u.over(v) {
                roll -= (u.wheel * 2.0).round() * low;
            }
            roll = ((roll / low).round() * low).clamp(0.0, (tall - v.h).max(0.0));
            let sy = u.ease(id("roll"), roll, 22.0);
            let mut hit = None;
            if v.h >= LOW {
                u.area = Some(v);
                g.clip(v);
                for (i, l) in lines.iter().enumerate() {
                    let (key, to) = (id(&l.key) ^ 0x51a1, i as f32 * low);
                    if to - sy < -low * 2.0 || to - sy > v.h + low * 2.0 {
                        u.jump(key, to);
                        continue;
                    }
                    let y = v.y + u.ease(key, to, 42.0) - sy;
                    let b = r(8.0, y, a.w - 16.0, low);
                    if u.over(b) && (u.hit || u.right) {
                        sel = Some(l.key.clone());
                        hit = Some(i);
                    }
                    let o = u.over(b) as u8 as f32;
                    let o = u.ease(key ^ 1, o, 28.0);
                    let on = u.ease(key ^ 2, (sel.as_ref() == Some(&l.key)) as u8 as f32, 24.0);
                    g.fill(b, 7.0, alpha(p.hover, o * 0.8 * (1.0 - on)));
                    g.fill(b, 7.0, alpha(p.sel, on));
                    icon(&l.path, b.x + 7.0, y + (low - 16.0) / 2.0, 1.0);
                    let t = amount(col, l.n[col]);
                    let tw = g.width(&t, 12.0, 400) + 2.0;
                    g.text(&l.name, r(b.x + 31.0, y, b.w - 31.0 - tw - 18.0, low), 12.5, 400, p.text, Al::L);
                    g.text(&t, r(b.right() - tw - 8.0, y, tw, low), 12.0, 400, p.sub, Al::R);
                }
                g.unclip();
                u.area = None;
            }
            let wide = r(a.w - pad - 20.0, 9.0, 26.0, 26.0);
            if !slim && !strip {
                let o = u.over(wide) as u8 as f32;
                let o = u.ease(id("wide"), o, 26.0);
                g.fill(wide, 7.0, alpha(p.hover, o));
                g.glyph("\u{E740}", wide, 11.0, mix4(p.sub, p.text, o));
            }
            // any other spot moves it, and a click there opens it
            let m = crate::mouse();
            if u.hit && hit.is_none() {
                grip = Some((u.mx, u.my));
                press = Some((m.x, m.y));
            }
            if let Some(q) = press.filter(|_| u.rel) {
                press = None;
                if ((m.x - q.0) as f32).hypot((m.y - q.1) as f32) < 5.0 * s {
                    match (0..n).find(|i| !strip && !slim && cell(*i).has(u.mx, u.my)) {
                        Some(i) => (sort, down, roll) = (i as i32, true, 0.0),
                        _ => open = true,
                    }
                }
            }
            open |= u.dbl && hit.is_some();
            if u.right {
                menu = hit;
                blank = hit.is_none();
            }
        });
        cx.keep(walls);
        if grip.is_some() && !cx.cfg.locked {
            self.hand = grip;
        }
        if let Some(i) = menu {
            let mut m = self.about(&lines[i]);
            m.insert(0, Entry::line());
            m.insert(0, Entry::new("Open", "\u{E740}", Cmd::TaskOpen));
            cx.menu = Some(m);
        } else if blank {
            cx.menu = Some(self.styles(cx));
        }
        (self.sel, self.sort, self.down, self.roll, self.press) = (sel, sort, down, roll, press);
        self.want |= open;
        mv || going || self.hand.is_some() || open
    }
}

fn mix4(a: C, b: C, k: f32) -> C {
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * k)
}
