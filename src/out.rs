// the task manager on its way out: the start animation of the docks, backwards. It plays in a window
// over the whole screen, so nothing of the real one has to change its size
use crate::anim::mix;
use crate::cfg::Look;
use crate::desk;
use crate::dock::{self, INTROS};
use crate::gfx::*;
use crate::tasks::Tasks;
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
    // what's in it, without the background; and how all of it looked on the screen, which is its background when blurred
    pic: Option<ID2D1Bitmap1>,
    shot: Back,
    cuts: Vec<f32>,
    kind: usize,
    // how wide the small round piece is
    small: f32,
    mode: usize,
    look: Look,
    // it had the docks' glass: the corners, and where this window is on the wallpaper
    own: Option<(f32, f32, f32)>,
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
        let shot = desk::shot(&cx.g, at[0], at[1], at[2], at[3])?;
        let c = cx.cfg.calm_tasks();
        // the colors are in the picture already
        let v = desk::screen();
        let own = (!c.plain && cx.wall.is_some()).then(|| (t.win.rad.unwrap_or(c.bend()), (x - v.left) as f32, (y - v.top) as f32));
        let look = if own.is_some() {
            c.dressed()
        } else {
            Look { opacity: 0.0, blur: 120.0, sat: 1.0, bright: 1.0, tint: 0.0, frost: 0.0, refract: 0.0, disp: 0.0, roam: false, ..c.look().clone() }
        };
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let hwnd = crate::window(crate::OUT, WS_POPUP, ex, x, y, w, h, None)?;
        let d = |a: i32, b: i32, w: i32, h: i32| r((a - x) as f32 / s, (b - y) as f32 / s, w as f32 / s, h as f32 / s);
        let mut o = Self {
            surf: cx.g.surf(hwnd, w as u32, h as u32, false)?,
            s,
            a: d(at[0], at[1], at[2], at[3]),
            area: d(m.left, m.top, m.right - m.left, m.bottom - m.top),
            pic,
            shot,
            cuts,
            kind: if c.intro { c.kind.min(INTROS.len() - 1) } else { 1 },
            small: c.icon + c.gap,
            mode: c.mode,
            look,
            own,
            t: 0.0,
            was: None,
            wait: crate::STAY,
        };
        o.draw(&cx.g, cx.wall.as_ref());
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
    pub fn frame(&mut self, g: &Gfx, wall: Option<&Back>, dt: f32) -> bool {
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
        self.draw(g, wall)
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

    fn draw(&mut self, g: &Gfx, wall: Option<&Back>) -> bool {
        if self.surf.begin(g, self.s).is_err() {
            return false;
        }
        let (t, a, k) = (self.t, self.a, self.small.min(self.a.w).min(self.a.h));
        let n = self.cuts.len() + 1;
        // when one row goes after the other
        let gap = 0.24 / n as f32;
        // its shape, its corners, how much of it is there, and how much of what's in it
        let bend = self.own.map_or(8.0, |o| o.0);
        let (mut q, mut rad, mut v, mut op, mut off, end) = (a, bend, 1.0, 1.0, (0.0, 0.0), [0.78, 0.26, 0.5, 0.5, 0.58, 0.58][self.kind]);
        match self.kind {
            0 => {
                // everything in it goes, it draws together into a round piece, and that slides off
                let m = soft(t / 0.42);
                let (w, h) = (mix(a.w, k, m), mix(a.h, k, m));
                let (go, z) = (self.away(k, k), fall((t - 0.36) / 0.42));
                off = (go.0 * z, go.1 * z);
                q = r(a.x + (a.w - w) / 2.0 + off.0, a.y + (a.h - h) / 2.0 + off.1, w, h);
                (rad, op) = (mix(bend, k / 2.0, m), 1.0 - soft(t / 0.18));
            }
            2 => {
                let (go, z) = (self.away(a.w, a.h), fall(t / 0.5));
                off = (go.0 * z, go.1 * z);
                q = r(a.x + off.0, a.y + off.1, a.w, a.h);
            }
            3 => {
                let w = mix(a.w, k, soft(t / 0.42));
                q = r(a.x + (a.w - w) / 2.0, a.y, w, a.h);
                (op, v) = (1.0 - soft(t / 0.2), 1.0 - soft((t - 0.32) / 0.18));
            }
            4 | 5 => v = 1.0 - soft((t - 0.38) / 0.2),
            _ => v = 1.0 - soft(t / 0.26),
        }
        let s = self.s;
        let own = self.own.and_then(|o| Some((wall?, o.1, o.2)));
        if own.is_some() {
            // it had no shadow
            g.even.set(3.0);
            g.glass(&self.surf, q, rad, self.mode, &self.look, 0.0, own, 1.0, 0.35 * soft(t / 0.15));
            g.even.set(0.0);
        } else {
            let back = Some((&self.shot, -(a.x + off.0) * s, -(a.y + off.1) * s));
            g.even.set(1.0);
            g.glass(&self.surf, q, rad, self.mode, &self.look, 0.0, back, 1.0, 0.35);
            g.even.set(0.0);
        }
        self.surf.pen(g, || {
            let Some(b) = &self.pic else { return };
            let (whole, to) = (r(0.0, 0.0, a.w * s, a.h * s), r(a.x + off.0, a.y + off.1, a.w, a.h));
            g.clip(q);
            if self.kind < 4 {
                g.part(b, whole, to, op);
            } else {
                let px = |y: f32| (y * s).round();
                let all: Vec<f32> = [0.0].into_iter().chain(self.cuts.iter().map(|y| px(*y))).chain([a.h * s]).collect();
                for (i, y) in all.windows(2).enumerate() {
                    let up = self.kind == 5;
                    let turn = if up { i } else { n - 1 - i };
                    // not before the picture on top is nearly gone, or everything is there twice
                    let z = soft((t - 0.06 - turn as f32 * gap) / 0.18);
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
            // it begins as exactly what was there
            if own.is_none() {
                g.part(&self.shot.sharp, whole, to, 1.0 - soft(t / 0.09));
            }
            g.unclip();
        });
        self.surf.fade(v);
        self.surf.show();
        t < end
    }
}
