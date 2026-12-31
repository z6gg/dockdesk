// the task manager on its way out: the start animation of the docks, backwards. It plays in a window
// over the whole screen, so nothing of the real one has to change its size
use crate::anim::mix;
use crate::cfg::Cfg;
use crate::dock::{self, INTROS};
use crate::gfx::*;
use crate::tasks::Tasks;
use crate::win::least;
use crate::Cx;
use windows::core::Result;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Out {
    pub surf: Surf,
    s: f32,
    // the window as it was, and the screen, in this one
    a: R,
    area: R,
    pic: Option<ID2D1Bitmap1>,
    cuts: Vec<f32>,
    kind: usize,
    // how wide the small round piece is
    small: f32,
    look: Cfg,
    t: f32,
    // the real one stays under it until this is on the screen for sure
    was: Option<Tasks>,
    wait: u8,
}

// gently off and gently to a stop
fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
// faster and faster
fn fall(x: f32) -> f32 {
    x.clamp(0.0, 1.0).powi(3)
}

impl Out {
    pub fn new(cx: &mut Cx, mut t: Tasks) -> Result<Self> {
        let (s, mut at) = (t.win.s, t.win.at());
        if crate::quiet() {
            at[0] += crate::AWAY;
        }
        let (pic, cuts) = t.picture(cx);
        let m = dock::monitor((at[0] + at[2] / 2) as f32, (at[1] + at[3] / 2) as f32, true);
        let far = (SHADOW * s) as i32;
        let (x, y) = (m.left.min(at[0] - far), m.top.min(at[1] - far));
        // a line short of the screen, or Windows takes it for a fullscreen app
        let (w, h) = (m.right.max(at[0] + at[2] + far) - x, m.bottom.max(at[1] + at[3] + far) - y - 1);
        let look = cx.cfg.calm();
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let hwnd = crate::window(crate::OUT, WS_POPUP, ex, x, y, w, h, None)?;
        let d = |a: i32, b: i32, w: i32, h: i32| r((a - x) as f32 / s, (b - y) as f32 / s, w as f32 / s, h as f32 / s);
        let mut o = Self {
            surf: cx.g.surf(hwnd, w as u32, h as u32, live_blur(look.mode, look.look()))?,
            s,
            a: d(at[0], at[1], at[2], at[3]),
            area: d(m.left, m.top, m.right - m.left, m.bottom - m.top),
            pic,
            cuts,
            kind: if look.intro { look.kind.min(INTROS.len() - 1) } else { 1 },
            small: look.icon + look.gap,
            look,
            t: 0.0,
            was: None,
            wait: 3,
        };
        o.draw(&cx.g);
        unsafe {
            // or Windows plays its own on top
            let on = 1i32;
            let _ = DwmSetWindowAttribute(t.win.surf.h, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4);
            let _ = ShowWindow(hwnd, SW_SHOWNA);
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        o.was = Some(t);
        Ok(o)
    }

    pub fn end(&mut self) {
        if let Some(t) = self.was.take() {
            crate::shut(t.win.surf.h);
        }
        crate::shut(self.surf.h);
    }

    // false once there's nothing left of it
    pub fn frame(&mut self, g: &Gfx, dt: f32) -> bool {
        if self.wait > 0 {
            self.wait -= 1;
            if self.wait == 0 {
                if let Some(t) = self.was.take() {
                    crate::shut(t.win.surf.h);
                }
            }
            return true;
        }
        self.t += dt;
        self.draw(g)
    }

    // out over the nearest edge, for something this big
    fn away(&self, w: f32, h: f32) -> (f32, f32) {
        let (e, (x, y)) = (self.area, self.a.mid());
        let d = [x - e.x, y - e.y, e.right() - x, e.bottom() - y];
        match (0..4).min_by(|i, j| d[*i].total_cmp(&d[*j])).unwrap() {
            0 => (-d[0] - w / 2.0 - SHADOW, 0.0),
            1 => (0.0, -d[1] - h / 2.0 - SHADOW),
            2 => (d[2] + w / 2.0 + SHADOW, 0.0),
            _ => (0.0, d[3] + h / 2.0 + SHADOW),
        }
    }

    fn draw(&mut self, g: &Gfx) -> bool {
        if self.surf.begin(g, self.s).is_err() {
            return false;
        }
        let (t, a, k) = (self.t, self.a, self.small.min(self.a.w).min(self.a.h));
        let n = self.cuts.len() + 1;
        // when one row goes after the other
        let gap = 0.24 / n as f32;
        // its shape, its corners, how much of it is there, and how much of what's in it
        let (mut q, mut rad, mut v, mut op, end) = (a, 8.0, 1.0, 1.0, [0.78, 0.26, 0.5, 0.5, 0.52, 0.52][self.kind]);
        match self.kind {
            0 => {
                // everything in it goes, it draws together into a round piece, and that slides off
                let m = soft(t / 0.42);
                let (w, h) = (mix(a.w, k, m), mix(a.h, k, m));
                let (go, z) = (self.away(k, k), fall((t - 0.36) / 0.42));
                q = r(a.x + (a.w - w) / 2.0 + go.0 * z, a.y + (a.h - h) / 2.0 + go.1 * z, w, h);
                (rad, op) = (mix(8.0, k / 2.0, m), 1.0 - soft(t / 0.18));
            }
            2 => {
                let (go, z) = (self.away(a.w, a.h), fall(t / 0.5));
                q = r(a.x + go.0 * z, a.y + go.1 * z, a.w, a.h);
            }
            3 => {
                let w = mix(a.w, k, soft(t / 0.42));
                q = r(a.x + (a.w - w) / 2.0, a.y, w, a.h);
                (op, v) = (1.0 - soft(t / 0.2), 1.0 - soft((t - 0.32) / 0.18));
            }
            4 | 5 => v = 1.0 - soft((t - 0.32) / 0.2),
            _ => v = 1.0 - soft(t / 0.26),
        }
        let c = &self.look;
        let _ = self.surf.hug(g, q, rad);
        g.glass(&self.surf, q, rad, c.mode, c.look(), least(c.mode), None, 1.0, 0.35);
        let s = self.s;
        self.surf.pen(g, || {
            let Some(b) = &self.pic else { return };
            g.clip(q);
            if self.kind < 4 {
                let (x, y) = if self.kind == 2 { (q.x, q.y) } else { (a.x, a.y) };
                g.part(b, r(0.0, 0.0, a.w * s, a.h * s), r(x, y, a.w, a.h), op);
            } else {
                let px = |y: f32| (y * s).round();
                let all: Vec<f32> = [0.0].into_iter().chain(self.cuts.iter().map(|y| px(*y))).chain([a.h * s]).collect();
                for (i, y) in all.windows(2).enumerate() {
                    let up = self.kind == 5;
                    let turn = if up { i } else { n - 1 - i };
                    let z = soft((t - turn as f32 * gap) / 0.18);
                    let to = r(a.x, a.y + y[0] / s, a.w, (y[1] - y[0]) / s);
                    let (mx, my) = to.mid();
                    if up {
                        g.xf(0.0, -70.0 * z * z, 1.0, mx, my);
                    } else {
                        g.xf(0.0, 0.0, 1.0 - 0.12 * z, mx, my);
                    }
                    g.part(b, r(0.0, y[0], a.w * s, y[1] - y[0]), to, 1.0 - z);
                }
                g.xf0();
            }
            g.unclip();
        });
        self.surf.fade(v);
        self.surf.show();
        t < end
    }
}
