// picks what goes into a dock
use crate::cfg::*;
use crate::gfx::*;
use crate::ui::*;
use crate::win::Win;
use crate::{Cmd, Cx};
use windows::core::Result;

const ROW: f32 = 46.0;

pub struct Pick {
    pub win: Win,
    pub dock: usize,
    find: String,
    scroll: f32,
    // the one Enter takes
    at: usize,
}

impl Pick {
    pub fn new(cx: &Cx) -> Result<Self> {
        let mut win = Win::new(cx, crate::PICK, "Add Items", 420.0, 560.0)?;
        // ready to type
        win.ui.focus = id("find");
        win.ui.edit = Some(Edit::new("", 13.5, 400, false));
        Ok(Self { win, dock: cx.cfg.at, find: String::new(), scroll: 0.0, at: 0 })
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let g = cx.g.clone();
        self.dock = self.dock.min(cx.cfg.docks.len() - 1);
        let look = cx.cfg.clone();
        let (dock, n) = (self.dock, look.docks.len());
        let (mut find, mut scroll, mut at) = (std::mem::take(&mut self.find), self.scroll, self.at);
        let mut out = vec![];
        let mut close = false;
        let s = self.win.s;
        let mv = self.win.frame(&g, &look, dt, |u, p, a| {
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
            if u.focus == 0 {
                u.focus = id("find");
                u.edit = Some(Edit::new(&find, 13.5, 400, false));
            }
            let was = find.clone();
            u.field(&g, p, id("find"), r(16.0, a.y + 4.0, a.w - 32.0, 36.0), &mut find, "Search");
            if was != find {
                (scroll, at) = (0.0, 0);
                u.jump(id("scroll"), 0.0);
            }
            let low = find.to_lowercase();
            let mut l: Vec<_> = cx.ents.iter().filter(|e| low.split_whitespace().all(|w| e.name.to_lowercase().contains(w))).cloned().collect();
            l.sort_by_key(|e| e.name.to_lowercase());
            at = at.min(l.len().saturating_sub(1));
            let v = r(8.0, a.y + 50.0, a.w - 16.0, a.h - 50.0 - 40.0);
            let tall = l.len() as f32 * ROW;
            let most = (tall - v.h).max(0.0);
            if u.over(v) {
                scroll -= u.wheel * ROW * 2.0;
            }
            if u.edit.is_some()
                && (at as f32 * ROW < scroll || (at + 1) as f32 * ROW > scroll + v.h)
                && u.wheel == 0.0
                && u.from(id("at"), at as f32, at as f32, 1000.0) != at as f32
            {
                scroll = scroll.min(at as f32 * ROW).max((at + 1) as f32 * ROW - v.h);
            }
            scroll = scroll.clamp(0.0, most);
            let sy = (u.ease(id("scroll"), scroll, 22.0) * s).round() / s;
            g.clip(v);
            u.area = Some(v);
            for (i, e) in l.iter().enumerate() {
                let key = id(&e.key);
                // rows glide to their new place as the list gets shorter
                let y = v.y + u.ease(key ^ 5, i as f32 * ROW, 26.0) - sy;
                let seen = u.from(key ^ 6, 0.0, 1.0, 24.0);
                if y > v.bottom() || y < v.y - ROW {
                    continue;
                }
                let b = r(v.x, y + 1.0, v.w - 4.0, ROW - 2.0);
                let mut on = look.dock(dock).has(&e.key);
                let there: Vec<&str> = (0..n).filter(|i| *i != dock && look.dock(*i).has(&e.key)).map(|i| look.dock(i).title.as_str()).collect();
                // without the desktop to go back to, the last place something is in keeps it
                let can = !on || look.desk || !there.is_empty();
                let hit = u.click(key, b) || enter && i == at;
                if hit && can {
                    on = !on;
                    out.push(Cmd::Put(e.key.clone(), dock, on));
                }
                let o = u.over(b) || i == at && !low.is_empty();
                let o = u.ease(key ^ 1, o as u8 as f32, 30.0);
                let q = u.ease(key ^ 2, on as u8 as f32, 26.0);
                g.fill(b, 10.0, alpha(p.hover, o * seen));
                if let Some(pic) = cx.icon(&e.key, (look.icon * s).round() as u32) {
                    let z = ((28.0 * s) as f32).round() / s;
                    g.bmp(&pic, r(((b.x + 12.0) * s).round() / s, ((b.y + (b.h - z) / 2.0) * s).round() / s, z, z), seen);
                }
                let ink = alpha(p.text, seen * if can { 1.0 } else { 0.55 });
                let w = b.w - 54.0 - 44.0;
                let sub = if !can {
                    "Only In This Dock".to_string()
                } else if there.is_empty() {
                    String::new()
                } else {
                    format!("In {}", there.join(", "))
                };
                if sub.is_empty() {
                    g.text(&e.name, r(b.x + 54.0, b.y, w, b.h), 13.5, 400, ink, Al::L);
                } else {
                    g.text(&e.name, r(b.x + 54.0, b.y + 4.0, w, 20.0), 13.5, 400, ink, Al::L);
                    g.text(&sub, r(b.x + 54.0, b.y + 23.0, w, 16.0), 11.5, 400, alpha(p.sub, seen), Al::L);
                }
                let c = r(b.right() - 34.0, b.y + (b.h - 20.0) / 2.0, 20.0, 20.0);
                let dim = seen * if can { 1.0 } else { 0.45 };
                g.stroke(c.grow(-0.75), 6.0, alpha(p.faint, (1.0 - q) * dim), 1.5);
                g.fill(c.grow(-(1.0 - q) * 4.0), 6.0, alpha(p.acc, q * dim));
                g.glyph("\u{E73E}", c, 11.0, alpha(p.on_acc, q * dim));
            }
            u.area = None;
            g.unclip();
            if l.is_empty() {
                g.text("Nothing by that name", r(v.x, v.y, v.w, 120.0), 13.5, 400, p.faint, Al::M);
            }
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                g.fill(r(a.right() - 7.0, v.y + (v.h - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, alpha(p.faint, 0.8));
            }
            g.fill(r(0.0, v.bottom(), a.w, 1.0), 0.0, p.line);
            let have = cx.ents.iter().filter(|e| look.dock(dock).has(&e.key)).count();
            let t = format!("{have} of {} in {}", cx.ents.len(), look.dock(dock).title);
            g.text(&t, r(18.0, v.bottom(), a.w - 36.0, 40.0), 12.5, 400, p.sub, Al::L);
        });
        (self.find, self.scroll, self.at) = (find, scroll, at);
        if close {
            cx.out.push(Cmd::PickDone);
        }
        cx.out.extend(out);
        mv
    }
}
