// picks what goes into a dock: icons of the desktop, apps, or anything else on this PC
use crate::anim::mix;
use crate::desk::{Ent, Job};
use crate::gfx::*;
use crate::ui::*;
use crate::win::Win;
use crate::{Cmd, Cx};
use windows::core::Result;

const PAGES: [(&str, &str); 3] = [("Desktop", "\u{E8FC}"), ("Apps", "\u{E71D}"), ("Other", "\u{E712}")];
const ROW: f32 = 52.0;
const HEAD: f32 = 36.0;

pub struct Pick {
    pub win: Win,
    pub dock: usize,
    page: usize,
    turn: f32,
    find: String,
    scroll: f32,
    // the one Enter takes
    at: usize,
}

enum Row {
    Head(&'static str),
    Icon(Ent),
    App(Ent),
}

impl Pick {
    pub fn new(cx: &Cx) -> Result<Self> {
        let mut win = Win::new(cx, crate::PICK, "Add Items", 700.0, 560.0)?;
        // ready to type
        win.ui.focus = id("find");
        win.ui.edit = Some(Edit::new("", 13.5, 400, false));
        let _ = cx.jobs.send(Job::Apps);
        Ok(Self { win, dock: cx.cfg.at, page: 0, turn: 1.0, find: String::new(), scroll: 0.0, at: 0 })
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let g = cx.g.clone();
        self.dock = self.dock.min(cx.cfg.docks.len() - 1);
        let look = cx.cfg.calm();
        let (dock, n) = (self.dock, look.docks.len());
        let (mut find, mut scroll, mut at, mut page, mut turn) = (std::mem::take(&mut self.find), self.scroll, self.at, self.page, self.turn);
        let mut out = vec![];
        let mut close = false;
        let s = self.win.s;
        let walls = cx.lend();
        let mv = self.win.frame(&g, &look, &walls, dt, |u, p, a| {
            let mut enter = false;
            u.keys.retain(|k| {
                match k {
                    0x26 => at = at.saturating_sub(1),
                    0x28 => at += 1,
                    0x0d => enter = true,
                    0x1b => close = true,
                    _ => return true,
                }
                false
            });
            // the same pages on the left as in the settings
            let slim = u.ease(id("slim"), (a.w < 560.0) as u8 as f32, 18.0);
            let sw = mix(192.0, 56.0, slim);
            if slim < 0.5 {
                if u.focus == 0 {
                    u.focus = id("find");
                    u.edit = Some(Edit::new(&find, 13.5, 400, false));
                }
                let was = find.clone();
                u.field(&g, p, id("find"), r(10.0, a.y + 6.0, sw - 16.0, 34.0), &mut find, "Search");
                if was != find {
                    (scroll, at) = (0.0, 0);
                    u.jump(id("scroll"), 0.0);
                }
            }
            let y0 = a.y + mix(50.0, 6.0, slim);
            let seek = !find.trim().is_empty();
            if let Some(i) = u.nav(&g, p, look.acc_on, &PAGES, page, seek, r(10.0, y0, sw - 16.0, 0.0), slim) {
                (page, turn, scroll, at) = (i, 0.0, 0.0, 0);
                find.clear();
                (u.focus, u.edit) = (0, None);
                u.jump(id("scroll"), 0.0);
            }
            turn = (turn + dt * 7.0).min(1.0);
            u.moving |= turn < 1.0;
            let e = 1.0 - (1.0 - turn).powi(3);
            let v = r(sw + 12.0, a.y, a.w - sw - 12.0, a.h);
            let (x, w) = (v.x + 12.0, v.w - 36.0);
            let title = &look.dock(dock).title;

            let low = find.to_lowercase();
            let hit = |e: &&Ent| low.split_whitespace().all(|w| e.name.to_lowercase().contains(w));
            let mut rows = vec![];
            if page == 0 || seek {
                let mut l: Vec<Ent> = cx.ents.iter().filter(hit).cloned().collect();
                l.sort_by_key(|e| e.name.to_lowercase());
                if seek && !l.is_empty() {
                    rows.push(Row::Head("Desktop"));
                }
                rows.extend(l.into_iter().map(Row::Icon));
            }
            if page == 1 || seek {
                let l: Vec<Ent> = cx.apps.iter().filter(hit).cloned().collect();
                if seek && !l.is_empty() {
                    rows.push(Row::Head("Apps"));
                }
                rows.extend(l.into_iter().map(Row::App));
            }
            let other = page == 2 && !seek;

            g.layer(v, e);
            let up = (1.0 - e) * 12.0;
            let have = cx.ents.iter().filter(|e| look.dock(dock).has(&e.key)).count();
            let (head, sub) = match (seek, page) {
                (true, _) => ("Search", format!("Desktop icons and apps to put in {title}")),
                (_, 0) => ("Desktop", format!("{have} of {} are in {title}", cx.ents.len())),
                (_, 1) => ("Apps", format!("Each one gets a shortcut in {title}")),
                _ => ("Other", format!("Anything on this PC can go in {title}")),
            };
            g.text(head, r(x, a.y + 4.0 + up, w, 40.0), 20.0, 600, p.text, Al::L);
            g.text(&sub, r(x, a.y + 40.0 + up, w, 20.0), 12.5, 400, p.sub, Al::L);
            let v = r(v.x, a.y + 68.0, v.w, a.h - 68.0);

            if other {
                let l = [("Files", "Documents, pictures, programs. They stay where they are and get a shortcut", false), ("Folders", "A shortcut to any folder", true)];
                for (i, (t, sub, folders)) in l.into_iter().enumerate() {
                    let b = r(x, v.y + up + i as f32 * 56.0, w, 56.0);
                    let bw = g.width("Choose", 13.0, 600).ceil() + 30.0;
                    g.text(t, r(b.x, b.y + 9.0, w - bw - 12.0, 20.0), 14.0, 400, p.text, Al::L);
                    g.text(sub, r(b.x, b.y + 29.0, w - bw - 12.0, 18.0), 12.0, 400, p.sub, Al::L);
                    g.fill(r(b.x, b.bottom() - 1.0, w, 1.0), 0.0, p.line);
                    if u.button(&g, p, id(t) ^ id("other"), r(b.right() - bw, b.y + 13.0, bw, 30.0), "Choose", true) {
                        out.push(Cmd::Browse(folders, dock));
                    }
                }
                g.text("You can also drop anything on a dock, from any window", r(x, v.y + up + 124.0, w, 20.0), 12.5, 400, p.sub, Al::L);
                g.unlayer();
                return;
            }

            let mut y = 0.0;
            let tops: Vec<f32> = rows
                .iter()
                .map(|q| {
                    let t = y;
                    y += if matches!(q, Row::Head(_)) { HEAD } else { ROW };
                    t
                })
                .collect();
            let tall = y + 12.0;
            let real: Vec<usize> = (0..rows.len()).filter(|i| !matches!(rows[*i], Row::Head(_))).collect();
            at = at.min(real.len().saturating_sub(1));
            let sel = real.get(at).copied().unwrap_or(0);
            let most = (tall - v.h).max(0.0);
            if u.over(v) {
                scroll -= u.wheel * ROW * 2.0;
            }
            // follows the arrow keys
            if u.from(id("at"), at as f32, at as f32, 1000.0) != at as f32 {
                if let Some(t) = tops.get(sel) {
                    scroll = scroll.min(*t).max(t + ROW - v.h);
                }
            }
            scroll = scroll.clamp(0.0, most);
            let sy = (u.ease(id("scroll"), scroll, 22.0) * s).round() / s;
            g.clip(v);
            u.area = Some(v);
            for (i, (q, t)) in rows.iter().zip(&tops).enumerate() {
                let (e, app) = match q {
                    Row::Head(t2) => {
                        g.text(t2, r(x, v.y + t - sy + up + 6.0, w, 24.0), 12.5, 600, p.sub, Al::L);
                        continue;
                    }
                    Row::Icon(e) => (e, false),
                    Row::App(e) => (e, true),
                };
                let key = id(&e.key);
                // rows glide to their new place as the list gets shorter
                let y = v.y + u.ease(key ^ 5, *t, 26.0) - sy + up;
                let seen = u.from(key ^ 6, 0.0, 1.0, 24.0);
                if y > v.bottom() || y < v.y - ROW {
                    continue;
                }
                let b = r(x, y, w, ROW);
                let go = enter && i == sel;
                let o = u.ease(key ^ 1, (i == sel && seek) as u8 as f32, 30.0);
                g.fill(r(b.x - 8.0, b.y + 1.0, b.w + 16.0, b.h - 3.0), 9.0, alpha(p.hover, o * seen));
                let px = if app { 28.0 } else { look.icon };
                if let Some(pic) = cx.icon(&e.key, (px * s).round() as u32) {
                    let z = ((28.0 * s) as f32).round() / s;
                    g.bmp(&pic, r((b.x * s).round() / s, ((b.y + (b.h - z) / 2.0) * s).round() / s, z, z), seen);
                }
                let (mut sub, mut can, mut room) = (String::new(), true, 52.0);
                if app {
                    // its shortcut is an icon like any other
                    let there = cx.ents.iter().find(|h| h.name == e.name);
                    if there.is_some_and(|h| look.dock(dock).has(&h.key)) {
                        room = 70.0;
                        g.text("Added", r(b.right() - room, b.y, room, b.h), 13.0, 600, alpha(p.sub, seen), Al::R);
                    } else {
                        room = g.width("Add", 13.0, 600).ceil() + 30.0;
                        if u.button(&g, p, key ^ 3, r(b.right() - room, b.y + 11.0, room, 30.0), "Add", true) || go {
                            out.push(match there {
                                Some(h) => Cmd::Bring(h.key.clone(), dock),
                                _ => Cmd::Fetch(vec![e.key.clone()], dock),
                            });
                        }
                    }
                } else {
                    let mut on = look.dock(dock).has(&e.key);
                    let there: Vec<&str> = (0..n).filter(|i| *i != dock && look.dock(*i).has(&e.key)).map(|i| look.dock(i).title.as_str()).collect();
                    // without the desktop to go back to, the last place something is in keeps it
                    can = !on || look.desk || !there.is_empty();
                    if !can {
                        sub = if n > 1 { "Only in this dock".into() } else { String::new() };
                    } else if !there.is_empty() {
                        sub = format!("In {}", there.join(", "));
                    }
                    let hit = u.toggle(&g, p, key, b, &mut on, can);
                    if hit || go && can {
                        on = on != (go && !hit);
                        out.push(Cmd::Put(e.key.clone(), dock, on));
                    }
                }
                let ink = alpha(p.text, seen * if can { 1.0 } else { 0.55 });
                let tw = b.w - 42.0 - room - 8.0;
                if sub.is_empty() {
                    g.text(&e.name, r(b.x + 42.0, b.y, tw, b.h), 14.0, 400, ink, Al::L);
                } else {
                    g.text(&e.name, r(b.x + 42.0, b.y + 7.0, tw, 20.0), 14.0, 400, ink, Al::L);
                    g.text(&sub, r(b.x + 42.0, b.y + 27.0, tw, 17.0), 12.0, 400, alpha(p.sub, seen), Al::L);
                }
                g.fill(r(b.x, b.bottom() - 1.0, b.w, 1.0), 0.0, alpha(p.line, seen));
            }
            u.area = None;
            g.unclip();
            if real.is_empty() {
                let t = if seek {
                    "Nothing by that name"
                } else if page == 1 {
                    "Looking for your apps"
                } else {
                    "The desktop is empty"
                };
                g.text(t, r(v.x, v.y, v.w, 120.0), 14.0, 400, p.faint, Al::M);
            }
            g.unlayer();
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                let o = u.over(v) as u8 as f32;
                let o = u.ease(id("bar on"), o, 12.0);
                g.fill(r(a.right() - 8.0, v.y + (v.h - 6.0 - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, alpha(p.faint, o));
            }
        });
        cx.keep(walls);
        (self.find, self.scroll, self.at, self.page, self.turn) = (find, scroll, at, page, turn);
        if close {
            cx.out.push(Cmd::PickDone);
        }
        cx.out.extend(out);
        mv
    }
}
