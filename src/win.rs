// a window with a title bar of our own, for the settings and the task manager
use crate::cfg::Cfg;
use crate::gfx::*;
use crate::ui::*;
use crate::Cx;
use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const BAR: f32 = 42.0;
// the three buttons at the right of the bar
pub const BTNS: f32 = 118.0;
const MIN: f32 = 0.5;

pub struct Win {
    pub surf: Surf,
    pub s: f32,
    pub ui: Ui,
    title: &'static str,
    track: bool,
}

impl Win {
    pub fn new(cx: &Cx, kind: isize, title: &'static str, w: f32, h: f32) -> Result<Self> {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let (px, py) = (p.x as f32, p.y as f32);
        let (s, a) = (crate::dock::dpi(px, py), crate::dock::work(px, py));
        let (w, h) = (((w * s) as i32).min(a.right - a.left - 20), ((h * s) as i32).min(a.bottom - a.top - 20));
        let (x, y) = ((a.left + a.right - w) / 2, (a.top + a.bottom - h) / 2);
        let hwnd = crate::window(kind, WS_OVERLAPPEDWINDOW, WS_EX_NOREDIRECTIONBITMAP, x, y, w, h, None)?;
        unsafe {
            let _ = SetWindowTextW(hwnd, &HSTRING::from(format!("{title} - Nook")));
            let m = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &m);
            let round = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
            let none = 0xfffffffeu32;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, &none as *const _ as _, 4);
        }
        let surf = cx.g.surf(hwnd, w as u32, h as u32, true)?;
        Ok(Self { surf, s, ui: Ui { mx: -1.0, my: -1.0, ..Default::default() }, title, track: false })
    }

    pub fn show(&self) {
        unsafe {
            let h = self.surf.h;
            let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
            let _ = SetForegroundWindow(h);
        }
    }

    pub fn event(&mut self, g: &Gfx, m: u32, w: usize, l: isize) {
        let u = &mut self.ui;
        if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) && m != WM_MOUSEWHEEL {
            (u.mx, u.my) = ((l & 0xffff) as i16 as f32 / self.s, (l >> 16 & 0xffff) as i16 as f32 / self.s);
            if !self.track {
                self.track = true;
                unsafe {
                    let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: self.surf.h,
                        dwHoverTime: 0,
                    });
                }
            }
        }
        match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                (u.down, u.hit) = (true, true);
                u.dbl = m == WM_LBUTTONDBLCLK;
                unsafe { SetCapture(self.surf.h) };
            }
            WM_LBUTTONUP => {
                (u.down, u.rel) = (false, true);
                unsafe {
                    let _ = ReleaseCapture();
                }
            }
            WM_RBUTTONUP => u.right = true,
            WM_MOUSEWHEEL => u.wheel += (w >> 16 & 0xffff) as i16 as f32 / 120.0,
            WM_MOUSELEAVE => {
                self.track = false;
                if !u.down {
                    (u.mx, u.my) = (-1.0, -1.0);
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => u.keys.push(w as u32),
            WM_CHAR => u.chars.extend(char::from_u32(w as u32).filter(|c| !c.is_control())),
            WM_SIZE if w as u32 != SIZE_MINIMIZED => self.surf.size(g, (l & 0xffff) as u32, (l >> 16 & 0xffff) as u32),
            WM_DPICHANGED => {
                self.s = (w & 0xffff) as f32 / 96.0;
                unsafe {
                    let r = *(l as *const RECT);
                    let _ = SetWindowPos(self.surf.h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            _ => {}
        }
    }

    // f draws below the bar; true while something moves
    pub fn frame(&mut self, g: &Gfx, c: &Cfg, wall: f32, dt: f32, f: impl FnOnce(&mut Ui, &Pal, R)) -> bool {
        if self.surf.begin(g, self.s).is_err() {
            return false;
        }
        let u = &mut self.ui;
        (u.dt, u.moving, u.hand, u.ibeam) = (dt, false, false, false);
        let (w, h) = (self.surf.w as f32 / self.s, self.surf.ht as f32 / self.s);
        let k = c.look();
        self.surf.live(live_blur(c.mode, k));
        // Windows rounds the corners itself, so the glass goes a bit beyond them
        g.glass(&self.surf, r(0.0, 0.0, w, h), 8.0, c.mode, k, MIN, None, 1.0, 0.0);
        let p = pal(c, wall, MIN);
        let hwnd = self.surf.h;
        let title = self.title;
        self.surf.pen(g, || {
            g.text(title, r(18.0, 0.0, w - BTNS - 20.0, BAR), 13.0, 600, p.text, Al::L);
            let big = unsafe { IsZoomed(hwnd).as_bool() };
            for (i, t) in ["\u{E921}", if big { "\u{E923}" } else { "\u{E922}" }, "\u{E8BB}"].iter().enumerate() {
                let b = r(w - BTNS + 6.0 + i as f32 * 36.0, 8.0, 32.0, 26.0);
                let key = id("bar") + i as u64 * 8;
                let hit = u.click(key, b);
                let o = u.over(b) as u8 as f32;
                let o = u.ease(key, o, 26.0);
                let q = (u.act == key) as u8 as f32;
                let q = u.ease(key ^ 1, q, 34.0);
                let red = i == 2;
                g.fill(b.grow(-q), 8.0, alpha(if red { hex(0xe5484d, 1.0) } else { p.hover }, o));
                let ink = if red { [0, 1, 2, 3].map(|j| p.sub[j] + (1.0 - p.sub[j]) * o) } else { p.sub };
                g.glyph(t, b, 10.0, ink);
                if hit {
                    unsafe {
                        let _ = match i {
                            0 => PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
                            1 => PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(if big { SC_RESTORE } else { SC_MAXIMIZE } as usize), LPARAM(0)),
                            _ => PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)),
                        };
                    }
                }
            }
            f(u, &p, r(0.0, BAR, w, h - BAR));
        });
        self.surf.show();
        let u = &mut self.ui;
        u.done();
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
