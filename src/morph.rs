// a window that turns into another one of its own: its glass goes from one place and size to the other, in a window
// that has room for both. A real one is never in step with what's drawn in it while its size changes
use crate::anim::mix;
use crate::cfg::Cfg;
use crate::desk;
use crate::gfx::*;
use crate::Cx;
use windows::core::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows::Win32::UI::WindowsAndMessaging::*;

const TIME: f32 = 0.38;

// how it looks at one end: where, how round, and what's in it
pub struct End {
    pub at: [i32; 4],
    pub rad: f32,
    pub pic: Option<ID2D1Bitmap1>,
}

pub struct Morph {
    surf: Surf,
    s: f32,
    org: (i32, i32),
    off: (f32, f32),
    a: End,
    b: End,
    t: f32,
    // frames until this one is on the screen, and at the end until the real one is
    pub wait: u8,
    pub end: u8,
}

fn soft(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Morph {
    pub fn new(cx: &Cx, real: HWND, s: f32, a: End, b: End) -> Result<Self> {
        let (x, y) = (a.at[0].min(b.at[0]) - 2, a.at[1].min(b.at[1]) - 2);
        let (w, h) = ((a.at[0] + a.at[2]).max(b.at[0] + b.at[2]) + 2 - x, (a.at[1] + a.at[3]).max(b.at[1] + b.at[3]) + 2 - y);
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let h0 = crate::window(crate::OUT, WS_POPUP, ex, x, y, w, h, None)?;
        let v = desk::screen();
        let mut m = Self {
            surf: cx.g.surf(h0, w as u32, h as u32, false)?,
            s,
            org: (x, y),
            off: ((x - v.left) as f32, (y - v.top) as f32),
            a,
            b,
            t: 0.0,
            wait: crate::STAY,
            end: 0,
        };
        m.draw(&cx.g, &cx.cfg.calm_tasks(), cx.wall.as_ref());
        unsafe {
            let on = 1i32;
            let _ = DwmSetWindowAttribute(h0, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as _, 4);
            let _ = ShowWindow(h0, SW_SHOWNA);
            // right behind the real one, which can't be seen meanwhile
            let _ = SetWindowPos(h0, Some(real), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        Ok(m)
    }
    pub fn becomes(&mut self, pic: Option<ID2D1Bitmap1>) {
        self.b.pic = pic;
    }
    pub fn close(&self) {
        crate::shut(self.surf.h);
    }
    // false once it's there
    pub fn step(&mut self, g: &Gfx, c: &Cfg, wall: Option<&Back>, dt: f32) -> bool {
        self.t = (self.t + dt.min(0.034) / TIME).min(1.0);
        self.draw(g, c, wall);
        self.t < 1.0
    }
    fn draw(&mut self, g: &Gfx, c: &Cfg, wall: Option<&Back>) {
        if self.surf.begin(g, self.s).is_err() {
            return;
        }
        let (s, t) = (self.s, self.t);
        let x = t.powf(0.8);
        let k = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
        let d = |q: &[i32; 4]| r((q[0] - self.org.0) as f32 / s, (q[1] - self.org.1) as f32 / s, q[2] as f32 / s, q[3] as f32 / s);
        let (a, b) = (d(&self.a.at), d(&self.b.at));
        let q = r(mix(a.x, b.x, k), mix(a.y, b.y, k), mix(a.w, b.w, k), mix(a.h, b.h, k));
        g.even.set(3.0);
        g.glass(&self.surf, q, mix(self.a.rad, self.b.rad, k), c.mode, &c.dressed(), 0.0, wall.map(|w| (w, self.off.0, self.off.1)), 1.0, 0.0);
        g.even.set(0.0);
        self.surf.pen(g, || {
            g.clip(q);
            // each is where it really is, so neither has to be stretched
            for (e, to, o) in [(&self.a, a, 1.0 - soft(k / 0.4)), (&self.b, b, soft((k - 0.35) / 0.55))] {
                if let Some(p) = e.pic.as_ref().filter(|_| o > 0.0) {
                    g.part(p, r(0.0, 0.0, e.at[2] as f32, e.at[3] as f32), to, o);
                }
            }
            g.unclip();
        });
        self.surf.show();
    }
}
