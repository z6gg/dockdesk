// a window with a title bar of our own, for the settings and the task manager
use crate::anim::Sp;
use crate::cfg::*;
use crate::gfx::*;
use crate::news::News;
use crate::ui::*;
use crate::{Cx, Walls};
use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const BAR: f32 = 42.0;
// the three buttons at the right of the bar
pub const BTNS: f32 = 118.0;
pub const LOGO: f32 = 20.0;
// what the task manager and the news have of them: only the X
pub const ONE: f32 = 46.0;
// the least there is of the background's own colour, so everything stays easy to read
pub fn least(mode: usize) -> f32 {
    [0.94, 0.8, 0.62][mode]
}

pub fn sink(h: HWND) {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

// the name at the top, and the buttons; which one was clicked
pub fn bar(u: &mut Ui, g: &Gfx, p: &Pal, a: R, title: &str, logo: Option<&ID2D1Bitmap1>, one: bool, big: bool) -> Option<usize> {
    let mut x = a.x + 18.0;
    if let Some(b) = logo {
        let s = g.scale();
        let q = |v: f32| (v * s).round() / s;
        let z = q(LOGO);
        g.bmp(b, r(a.x + q(16.0), a.y + q((BAR - z) / 2.0), z, z), 1.0);
        x = a.x + 45.0;
    }
    let btns = if one { ONE } else { BTNS };
    g.text(title, r(x, a.y, a.right() - btns - x - 2.0, BAR), if logo.is_some() { 13.5 } else { 13.0 }, 600, p.text, Al::L);
    let mut out = None;
    for (i, t) in ["\u{E921}", if big { "\u{E923}" } else { "\u{E922}" }, "\u{E8BB}"].iter().enumerate().skip(one as usize * 2) {
        let b = r(a.right() - 112.0 + i as f32 * 36.0, a.y + 8.0, 32.0, 26.0);
        let key = id("bar") + i as u64 * 8;
        if u.click(key, b) {
            out = Some(i);
        }
        let o = u.over(b) as u8 as f32;
        let o = u.ease(key, o, 26.0);
        let q = (u.act == key) as u8 as f32;
        let q = u.ease(key ^ 1, q, 34.0);
        let red = i == 2;
        g.fill(b.grow(-q), 8.0, alpha(if red { hex(0xe5484d, 1.0) } else { p.hover }, o));
        let ink = if red { [0, 1, 2, 3].map(|j| p.sub[j] + (1.0 - p.sub[j]) * o) } else { p.sub };
        g.glyph(t, b, 10.0, ink);
    }
    out
}

pub struct Win {
    pub surf: Surf,
    pub s: f32,
    pub ui: Ui,
    title: &'static str,
    logo: Option<ID2D1Bitmap1>,
    ink: Ink,
    track: bool,
    one: bool,
    // its corners are cut by us and not by Windows
    own: bool,
    vis: Sp,
    // the next frame is only for a picture of it, without the background
    pub want: bool,
    // for that many frames it comes without the blur, which is on the screen before the rest
    pub plain: u8,
    pub pic: Option<ID2D1Bitmap1>,
    // without the bar at the top, with other corners, and not to be seen for now
    pub bare: bool,
    pub rad: Option<f32>,
    pub veil: bool,
}

impl Win {
    pub fn new(cx: &Cx, kind: isize, title: &'static str, w: f32, h: f32) -> Result<Self> {
        let p = crate::mouse();
        let (px, py) = (p.x as f32, p.y as f32);
        let (s, a) = (crate::dock::dpi(px, py), crate::dock::work(px, py));
        let (w, h) = (((w * s) as i32).min(a.right - a.left - 20), ((h * s) as i32).min(a.bottom - a.top - 20));
        let (mut x, mut y, mut w, mut h) = ((a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2, w, h);
        let one = kind == crate::TASKS || kind == crate::NEWS;
        let (mut st, mut ex, mut owner) = (WS_OVERLAPPEDWINDOW.0 & !WS_SYSMENU.0, WS_EX_NOREDIRECTIONBITMAP, None);
        let mut s = s;
        if kind == crate::NEWS {
            st &= !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
            ex |= WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let far = (16.0 * s) as i32;
            (x, y) = (a.right - w - far, a.bottom - h - far);
        } else if one {
            // it belongs to the desktop, like a dock
            st &= !(WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0);
            ex |= WS_EX_TOOLWINDOW;
            owner = crate::desk::progman();
            if let Some(q) = cx.cfg.tasks_place() {
                let b = RECT { left: q[0], top: q[1], right: q[0] + q[2], bottom: q[1] + 40 };
                if !unsafe { MonitorFromRect(&b, MONITOR_DEFAULTTONULL) }.is_invalid() {
                    [x, y, w, h] = q;
                    s = crate::dock::dpi((x + w / 2) as f32, (y + h / 2) as f32);
                }
            }
        }
        let hwnd = crate::window(kind, WINDOW_STYLE(st), ex, x, y, w, h, owner)?;
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(if title == "DockDesk" { "DockDesk".into() } else { format!("{title} - DockDesk") }));
            let m = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            let none = 0xfffffffeu32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
        }
        let surf = cx.g.surf(hwnd, w as u32, h as u32, true)?;
        let logo = if title == "DockDesk" || kind == crate::PICK { crate::desk::logo(&cx.g, (LOGO * s).round() as i32) } else { None };
        Ok(Self {
            surf,
            s,
            ui: Ui { mx: -1.0, my: -1.0, ..Default::default() },
            title,
            logo,
            ink: Ink::default(),
            track: false,
            one,
            own: false,
            vis: Sp { x: 0.0, v: 0.0, to: 1.0 },
            want: false,
            plain: 0,
            pic: None,
            bare: false,
            rad: None,
            veil: false,
        })
    }

    pub fn show(&mut self, front: bool) {
        self.vis.to = 1.0;
        crate::show(self.surf.h, front);
    }
    pub fn hide(&mut self) {
        self.vis.to = 0.0;
    }
    // not hidden after all; or there at once
    pub fn stay(&mut self, now: bool) {
        self.vis.to = 1.0;
        if now {
            self.vis.set(1.0);
        }
    }
    pub fn put(&self, x: i32, y: i32) {
        unsafe {
            let _ = SetWindowPos(self.surf.h, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    pub fn size(&mut self, g: &Gfx, a: [i32; 4]) {
        let x = a[0] - if crate::quiet() { crate::AWAY } else { 0 };
        unsafe {
            let _ = SetWindowPos(self.surf.h, None, x, a[1], a[2], a[3], SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.surf.size(g, a[2] as u32, a[3] as u32);
    }
    // faded away after hide()
    pub fn gone(&self) -> bool {
        self.vis.to == 0.0 && self.vis.x < 0.01
    }
    // back down on the desktop, behind every other window
    pub fn sink(&self) {
        sink(self.surf.h);
    }
    pub fn at(&self) -> [i32; 4] {
        let mut r = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.surf.h, &mut r);
        }
        [r.left, r.top, r.right - r.left, r.bottom - r.top]
    }

    pub fn event(&mut self, g: &Gfx, m: u32, w: usize, l: isize) {
        let u = &mut self.ui;
        if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) && m != WM_MOUSEWHEEL && m != WM_MOUSEHWHEEL {
            (u.mx, u.my) = ((l & 0xffff) as i16 as f32 / self.s, (l >> 16 & 0xffff) as i16 as f32 / self.s);
            if !self.track {
                self.track = true;
                crate::track(self.surf.h);
            }
        }
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                (u.down, u.hit) = (true, true);
                u.dbl = m == WM_LBUTTONDBLCLK;
                crate::hold(self.surf.h);
            }
            WM_LBUTTONUP => {
                (u.down, u.rel) = (false, true);
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            WM_RBUTTONUP => u.right = true,
            WM_MOUSEWHEEL => u.wheel += (w >> 16 & 0xffff) as i16 as f32 / 120.0,
            // another window took the mouse in the middle of it
            WM_CAPTURECHANGED if unsafe { GetCapture() } != self.surf.h => u.down = false,
            WM_MOUSELEAVE => {
                self.track = false;
                if !u.down {
                    (u.mx, u.my) = (-1.0, -1.0);
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => u.keys.push(w as u32),
            crate::WM_COMBO => u.combos.push((w as u32 >> 16, w as u32 & 0xffff)),
            WM_CHAR => u.chars.extend(char::from_u32(w as u32).filter(|c| !c.is_control())),
            WM_SIZE if w as u32 != SIZE_MINIMIZED => self.surf.size(g, (l & 0xffff) as u32, (l >> 16 & 0xffff) as u32),
            WM_DPICHANGED => {
                self.s = (w & 0xffff) as f32 / 96.0;
                if self.logo.is_some() {
                    self.logo = crate::desk::logo(g, (LOGO * self.s).round() as i32);
                }
            }
            _ => {}
        }
    }

    // Windows only knows small corners, and its shadow would have the same
    fn corners(&mut self, own: bool) {
        if std::mem::replace(&mut self.own, own) == own {
            return;
        }
        let round = if own { DWMWCP_DONOTROUND } else { DWMWCP_ROUND };
        let m = MARGINS { cyTopHeight: !own as i32, ..Default::default() };
        unsafe {
            let _ = DwmSetWindowAttribute(self.surf.h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            let _ = DwmExtendFrameIntoClientArea(self.surf.h, &m);
        }
    }
    // the docks' own glass over the wallpaper, or what's easy to read over whatever is behind it.
    // Gives how light it is there, and the least there is of its own color
    fn under(&mut self, g: &Gfx, c: &Cfg, walls: &Walls) -> (f32, f32) {
        let (w, h) = (self.surf.w as f32 / self.s, self.surf.ht as f32 / self.s);
        let rad = if unsafe { IsZoomed(self.surf.h).as_bool() } { 0.0 } else { self.rad.unwrap_or(c.bend()) };
        let min = if c.plain { least(c.mode) } else { 0.0 };
        let wall = walls.now.as_ref().filter(|_| !c.plain);
        self.corners(wall.is_some());
        self.surf.live(self.plain == 0 && wall.is_none() && live_blur(c.mode, c.look()));
        let a = r(0.0, 0.0, w, h);
        let Some(b) = wall else {
            if !self.want {
                // Windows rounds the corners itself, the glass is under all of them
                g.even.set(2.0);
                g.glass(&self.surf, a, rad.min(8.0), c.mode, c.look(), min, None, 1.0, 0.0);
                g.even.set(0.0);
            }
            return (0.2, min);
        };
        let (at, v) = (self.at(), crate::desk::screen());
        let (x, y) = ((at[0] + if crate::quiet() { crate::AWAY } else { 0 } - v.left) as f32, (at[1] - v.top) as f32);
        if !self.want {
            let k = c.dressed();
            let was = walls.was.as_ref().filter(|_| walls.t < 1.0);
            g.even.set(3.0);
            if let Some(o) = was {
                g.glass(&self.surf, a, rad, c.mode, &k, min, Some((o, x, y)), 1.0, 0.0);
            }
            g.glass(&self.surf, a, rad, c.mode, &k, min, Some((b, x, y)), if was.is_some() { walls.t } else { 1.0 }, 0.0);
            g.even.set(0.0);
        }
        (b.lum, min)
    }

    // f draws below the bar; true while something moves
    pub fn frame(&mut self, g: &Gfx, c: &Cfg, walls: &Walls, dt: f32, f: impl FnOnce(&mut Ui, &Pal, R)) -> bool {
        self.frame_with(g, c, walls, dt, None, f)
    }
    // the same with a popup in it, which has the mouse and the keys for itself
    pub fn frame_with(&mut self, g: &Gfx, c: &Cfg, walls: &Walls, dt: f32, mut news: Option<&mut News>, f: impl FnOnce(&mut Ui, &Pal, R)) -> bool {
        if self.surf.begin(g, self.s).is_err() {
            return false;
        }
        let mouse = (self.ui.mx, self.ui.my, self.ui.down);
        if let Some(n) = &mut news {
            n.take(&mut self.ui);
        }
        let u = &mut self.ui;
        (u.dt, u.moving, u.hand, u.ibeam) = (dt, false, false, false);
        let (w, h) = (self.surf.w as f32 / self.s, self.surf.ht as f32 / self.s);
        let (lum, min) = self.under(g, c, walls);
        self.plain = self.plain.saturating_sub(1);
        let (p, inking) = self.ink.pal(c, lum, min, dt);
        let fading = self.vis.step(dt, 18.0);
        self.surf.fade(if self.veil { 0.0 } else { self.vis.x.clamp(0.0, 1.0) });
        if self.vis.to == 0.0 && !fading {
            crate::LEAVING.set(true);
            unsafe {
                let _ = ShowWindow(self.surf.h, SW_HIDE);
            }
            crate::LEAVING.set(false);
        }
        let u = &mut self.ui;
        u.moving = inking || fading;
        let hwnd = self.surf.h;
        let (title, one, logo) = (self.title, self.one, self.logo.as_ref());
        let bare = self.bare;
        self.surf.pen(g, || {
            if bare {
                return f(u, &p, r(0.0, 0.0, w, h));
            }
            let big = unsafe { IsZoomed(hwnd).as_bool() };
            if let Some(i) = bar(u, g, &p, r(0.0, 0.0, w, h), title, logo, one, big) {
                unsafe {
                    let _ = match i {
                        0 => PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
                        1 => PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(if big { SC_RESTORE } else { SC_MAXIMIZE } as usize), LPARAM(0)),
                        _ => PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                    };
                }
            }
            f(u, &p, r(0.0, BAR, w, h - BAR));
        });
        if std::mem::take(&mut self.want) {
            self.pic = self.surf.copy(g).ok();
            return false;
        }
        if let Some(n) = news {
            n.card(&self.surf, g, c, dt, &mut self.ui);
        }
        self.surf.show();
        let u = &mut self.ui;
        u.done();
        (u.mx, u.my, u.down) = mouse;
        crate::cursor(if u.ibeam {
            IDC_IBEAM
        } else if u.hand {
            IDC_HAND
        } else {
            IDC_ARROW
        });
        u.moving
    }
}
