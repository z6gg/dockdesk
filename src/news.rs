// the small window that says there's a newer version, and afterwards what's new in it
use crate::gfx::*;
use crate::ui::*;
use crate::update::{self, Line, St};
use crate::win::{Win, BAR};
use crate::{Cmd, Cx};
use windows::core::Result;

const W: f32 = 372.0;
const LINE: f32 = 24.0;

// a piece of text and where it goes: indent, y, size, weight, how bright, and with a dot before it
struct Bit(f32, f32, f32, u16, bool, bool, String);

pub struct News {
    pub win: Win,
    bits: Vec<Bit>,
    tall: f32,
    scroll: f32,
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

impl News {
    pub fn new(cx: &Cx) -> Result<Self> {
        let n = cx.up.new.as_ref().map_or(0, |n| n.notes.len().min(4)) as f32;
        let win = Win::new(cx, crate::NEWS, "DockDesk", W, BAR + 54.0 + n * LINE + if n > 0.0 { 12.0 } else { 0.0 } + 66.0)?;
        Ok(Self { win, bits: vec![], tall: 0.0, scroll: 0.0 })
    }

    pub fn changes(cx: &Cx, was: &str) -> Result<Self> {
        let (wide, mut y, mut bits) = (440.0, 0.0, vec![]);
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
                        for s in wrap(&cx.g, &t, size, wt, wide - 40.0 - 26.0) {
                            bits.push(Bit(16.0, y, size, wt, wt == 600, std::mem::take(&mut dot), s));
                            y += 19.0;
                        }
                    }
                    y += 9.0;
                }
            }
        }
        let win = Win::new(cx, crate::NEWS, "DockDesk", wide, (BAR + 46.0 + y + 70.0).min(560.0))?;
        Ok(Self { win, bits, tall: y, scroll: 0.0 })
    }
    // it's about the version that runs now
    pub fn old(&self) -> bool {
        !self.bits.is_empty()
    }

    fn list(&mut self, cx: &mut Cx, dt: f32) -> bool {
        let (g, look) = (cx.g.clone(), cx.cfg.clone());
        let (bits, tall, mut scroll) = (&self.bits, self.tall, self.scroll);
        let mut out = vec![];
        let mv = self.win.frame(&g, &look, dt, |u, p, a| {
            let (x, w) = (20.0, a.w - 40.0);
            g.text(&format!("What's New In {}", update::ver()), r(x, a.y + 4.0, w, 28.0), 18.0, 600, p.text, Al::L);
            let v = r(0.0, a.y + 42.0, a.w, a.h - 42.0 - 64.0);
            let most = (tall - v.h).max(0.0);
            scroll = (scroll - u.wheel * 60.0).clamp(0.0, most);
            let sy = u.ease(id("scroll"), scroll, 22.0);
            g.clip(v);
            for Bit(dx, y, size, wt, lit, dot, t) in bits {
                let y = v.y + y - sy;
                if *dot {
                    g.fill(r(x + 2.0, y + 7.5, 4.0, 4.0), 2.0, p.acc);
                }
                g.text(t, r(x + dx, y, w - dx, 19.0), *size, *wt, if *lit { p.text } else { p.sub }, Al::L);
            }
            g.unclip();
            if most > 0.0 {
                let h = (v.h * v.h / tall).max(30.0);
                g.fill(r(a.right() - 8.0, v.y + (v.h - h) * (sy / most).clamp(0.0, 1.0), 3.0, h), 2.0, p.faint);
            }
            let (y, half) = (a.bottom() - 54.0, (w - 10.0) / 2.0);
            if u.main_button(&g, p, id("done"), r(x, y, half, 34.0), "Done") {
                out.push(Cmd::NewsDone);
            }
            if u.button(&g, p, id("all"), r(x + half + 10.0, y, half, 34.0), "All Versions", true) {
                out.push(Cmd::Web(format!("{}/releases", update::HOME)));
            }
        });
        self.scroll = scroll;
        cx.out.extend(out);
        mv
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
        if self.old() {
            return self.list(cx, dt);
        }
        let g = cx.g.clone();
        let (look, up) = (cx.cfg.clone(), cx.up.clone());
        let mut out = vec![];
        let mv = self.win.frame(&g, &look, dt, |u, p, a| {
            let Some(n) = &up.new else { return };
            let (x, w) = (20.0, a.w - 40.0);
            g.text(&format!("DockDesk {} Is Here", n.ver), r(x, a.y + 4.0, w, 26.0), 18.0, 600, p.text, Al::L);
            g.text(&format!("You have {}", update::ver()), r(x, a.y + 30.0, w, 18.0), 12.5, 400, p.sub, Al::L);
            for (i, l) in n.notes.iter().take(4).enumerate() {
                let y = a.y + 58.0 + i as f32 * LINE;
                g.fill(r(x + 2.0, y + 10.0, 4.0, 4.0), 2.0, p.acc);
                g.text(l, r(x + 16.0, y, w - 16.0, LINE), 13.0, 400, p.text, Al::L);
            }
            let y = a.bottom() - 54.0;
            if let St::Loading(k) = up.st {
                let k = u.ease(id("load"), k, 14.0);
                g.text("Downloading", r(x, y - 4.0, w, 20.0), 12.5, 400, p.sub, Al::L);
                g.text(&format!("{:.0}%", k * 100.0), r(x, y - 4.0, w, 20.0), 12.5, 400, p.sub, Al::R);
                g.fill(r(x, y + 22.0, w, 6.0), 3.0, p.field);
                g.fill(r(x, y + 22.0, (w * k).max(6.0), 6.0), 3.0, p.acc);
                return;
            }
            let half = (w - 10.0) / 2.0;
            if let St::Failed(why) = up.st {
                g.text(why, r(x, y - 24.0, w, 20.0), 12.5, 400, p.sub, Al::L);
            }
            if u.main_button(&g, p, id("go"), r(x, y, half, 34.0), if matches!(up.st, St::Failed(_)) { "Try Again" } else { "Update" }) {
                out.push(Cmd::Update);
            }
            if u.button(&g, p, id("later"), r(x + half + 10.0, y, half, 34.0), "Later", true) {
                out.push(Cmd::NewsDone);
            }
        });
        cx.out.extend(out);
        mv
    }
}
