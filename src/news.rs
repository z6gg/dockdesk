// the small window that says there's a newer version
use crate::gfx::*;
use crate::ui::*;
use crate::update::{self, St};
use crate::win::{Win, BAR};
use crate::{Cmd, Cx};
use windows::core::Result;

const W: f32 = 372.0;
const LINE: f32 = 24.0;

pub struct News {
    pub win: Win,
}

impl News {
    pub fn new(cx: &Cx) -> Result<Self> {
        let n = cx.up.new.as_ref().map_or(0, |n| n.notes.len().min(4)) as f32;
        Ok(Self { win: Win::new(cx, crate::NEWS, "DockDesk", W, BAR + 54.0 + n * LINE + if n > 0.0 { 12.0 } else { 0.0 } + 66.0)? })
    }

    pub fn frame(&mut self, cx: &mut Cx, dt: f32) -> bool {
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
