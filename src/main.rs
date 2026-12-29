#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod anim;
mod badge;
mod cfg;
mod desk;
mod dock;
mod drag;
mod fall;
mod gfx;
mod menu;
mod procs;
mod settings;
mod tasks;
mod ui;
mod win;

use cfg::Cfg;
use desk::{Ent, Job, Msg};
use dock::{Dock, What};
use gfx::{Back, Gfx};
use menu::{Entry, Menu};
use settings::Settings;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use tasks::Tasks;
use windows::core::{w, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// what kind of window it is, kept with the window
pub const MAIN: isize = 1;
pub const DOCK: isize = 2;
pub const MENU: isize = 3;
pub const SETS: isize = 4;
pub const TASKS: isize = 5;
// the picture of the desktop that covers its icons while they go
const VEIL: isize = 6;

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
pub const WM_LIST: u32 = WM_APP + 3;
const WM_ASK: u32 = WM_APP + 4;
pub const WM_DROP: u32 = WM_APP + 5;
const WM_WALLP: u32 = WM_APP + 6;
pub const WM_VEIL: u32 = WM_APP + 7;

const T_START: usize = 1;
const T_WALL: usize = 2;
const T_QUIT: usize = 3;
const T_SAVE: usize = 4;
const T_LIST: usize = 5;
const T_MODAL: usize = 6;
const T_WATCH: usize = 7;
const T_BADGE: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag {
    Title,
    Tabs,
    TabsHide,
    Labels,
    Outline,
    Fit,
    Lock,
}

#[derive(Clone, PartialEq)]
pub enum Cmd {
    Nothing,
    Settings,
    Tasks,
    Quit,
    Hide,
    Changed,
    Replay,
    Refresh,
    Sync,
    NewFolder,
    EmptyBin,
    NewTab,
    DelTab(usize),
    MoveTab(usize, usize),
    Rename(What),
    ToTab(String, usize),
    NewDock,
    DelDock(usize),
    ToDock(String, usize),
    // an icon from another dock was let go here, in screen pixels
    Land(String, isize, i32, i32),
    Unfold(String),
    Ungroup(String),
    Eject(String),
    Wear(usize),
    Flag(Flag),
    Mode(usize),
    Open(String, bool),
    Reveal(String),
    Copy(String),
    Delete(String),
    Props(String),
    DragOut(String),
    Kill(Vec<u32>),
}

// what every window gets to work with
pub struct Cx {
    pub cfg: Cfg,
    pub g: Rc<Gfx>,
    pub wall: Option<Back>,
    // the one before, while the new one fades in over it
    pub wall_was: Option<Back>,
    pub wall_t: f32,
    pub ents: Vec<Ent>,
    pub pics: HashMap<String, (ID2D1Bitmap1, u32)>,
    asked: HashSet<(String, u32)>,
    jobs: Sender<Job>,
    pub out: Vec<Cmd>,
    pub menu: Option<Vec<Entry>>,
    pub dirty: bool,
}

impl Cx {
    // the picture there is, also when a better sized one is still on its way
    pub fn icon(&mut self, key: &str, px: u32) -> Option<ID2D1Bitmap1> {
        let have = self.pics.get(key);
        if have.is_none_or(|h| h.1 != px) && self.asked.insert((key.into(), px)) {
            let _ = self.jobs.send(Job::Icon(key.into(), px));
        }
        have.map(|h| h.0.clone())
    }
}

struct Veil {
    surf: gfx::Surf,
    show: bool,
    t: f32,
    k: anim::Sp,
    done: bool,
}

struct App {
    cx: Cx,
    main: HWND,
    docks: Vec<Dock>,
    // the one that was used last, and the one the menu is about
    cur: usize,
    asked: usize,
    veil: Option<Veil>,
    sig: String,
    badge: String,
    icons: [HICON; 2],
    last_dt: f32,
    menu: Option<Menu>,
    sets: Option<Settings>,
    tasks: Option<Tasks>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    live: [bool; 4],
    last: Option<Instant>,
    begun: bool,
    listed: bool,
    hidden: bool,
    auto: bool,
}

struct Ev {
    k: isize,
    h: isize,
    m: u32,
    w: usize,
    l: isize,
}

thread_local! {
    static Q: RefCell<VecDeque<Ev>> = const { RefCell::new(VecDeque::new()) };
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static CUR: Cell<PCWSTR> = const { Cell::new(IDC_ARROW) };
    static AT: Cell<POINT> = const { Cell::new(POINT { x: 0, y: 0 }) };
    static TYPING: Cell<bool> = const { Cell::new(false) };
    // set while the dock itself hides its window
    pub static LEAVING: Cell<bool> = const { Cell::new(false) };
    // things with a message loop of their own, run when nothing is borrowed
    static LATER: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(vec![]) };
}
static MAIN_H: AtomicIsize = AtomicIsize::new(0);

pub fn log(s: &str) {
    use std::io::Write;
    let p = cfg::dir().join("log.txt");
    if std::fs::metadata(&p).is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(&p);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "{t} {s}");
    }
}

pub fn post(m: u32, w: usize, l: isize) {
    unsafe {
        let _ = PostMessageW(Some(HWND(MAIN_H.load(Relaxed) as _)), m, WPARAM(w), LPARAM(l));
    }
}
// for tests: with DOCKDESK_DIR set everything stays off the screen, beside one that's in use, with settings of its own
pub fn quiet() -> bool {
    static Q: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *Q.get_or_init(|| std::env::var("DOCKDESK_DIR").is_ok())
}
const AWAY: i32 = 20000;

pub fn show(h: HWND, front: bool) {
    unsafe {
        let back = IsIconic(h).as_bool();
        let _ = ShowWindow(
            h,
            if quiet() || !front {
                SW_SHOWNA
            } else if back {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        if front {
            focus(h);
        }
    }
}
pub fn focus(h: HWND) {
    if !quiet() {
        unsafe {
            let _ = SetForegroundWindow(h);
            let _ = SetFocus(Some(h));
        }
    }
}
pub fn hold(h: HWND) {
    if !quiet() {
        unsafe { SetCapture(h) };
    }
}
pub fn track(h: HWND) {
    if !quiet() {
        unsafe {
            let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 });
        }
    }
}
pub fn mouse() -> POINT {
    let mut p = POINT::default();
    if quiet() {
        return AT.get();
    }
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    p
}

pub fn wake() {
    post(WM_WAKE, 0, 0);
}
pub fn cursor(c: PCWSTR) {
    if CUR.replace(c) != c {
        unsafe {
            let _ = SetCursor(LoadCursorW(None, c).ok());
        }
    }
}

// starts over, for what can't be picked up again: a lost graphics card, a restarted Explorer
pub fn again(why: &str) -> ! {
    log(&format!("starting over: {why}"));
    let _ = std::process::Command::new(desk::exe()).arg("--again").spawn();
    std::process::exit(0)
}

pub fn window(kind: isize, st: WINDOW_STYLE, ex: WINDOW_EX_STYLE, x: i32, y: i32, w: i32, h: i32, owner: Option<HWND>) -> Result<HWND> {
    unsafe {
        let class = if quiet() { w!("DockDeskTest") } else { w!("DockDeskWindow") };
        let (x, owner) = if quiet() { (x - AWAY, None) } else { (x, owner) };
        let inst = GetModuleHandleW(None)?;
        let icon = LoadIconW(Some(inst.into()), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, hIcon: icon, ..Default::default() });
        let name = if kind == MAIN { w!("DockDeskMain") } else { w!("DockDesk") };
        let h = CreateWindowExW(ex, class, name, st, x, y, w, h, owner, None, Some(inst.into()), Some(kind as *const _))?;
        if quiet() {
            let on = 1i32;
            let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &on as *const _ as _, 4);
        }
        Ok(h)
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_NCCREATE {
        SetWindowLongPtrW(h, GWLP_USERDATA, (*(l.0 as *const CREATESTRUCTW)).lpCreateParams as isize);
    }
    let k = GetWindowLongPtrW(h, GWLP_USERDATA);
    let framed = k == SETS || k == TASKS;
    let push = || Q.with(|q| q.borrow_mut().push_back(Ev { k, h: h.0 as isize, m, w: w.0, l: l.0 }));
    match m {
        WM_SETCURSOR if k != MAIN && (l.0 & 0xffff) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(None, CUR.get()).ok());
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE if k == DOCK && !TYPING.get() => return LRESULT(MA_NOACTIVATE as isize),
        // the dock stays on the desktop, whatever happens to it
        WM_WINDOWPOSCHANGING if k == DOCK || k == VEIL => {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            if p.flags.0 & SWP_NOZORDER.0 == 0 {
                p.hwndInsertAfter = HWND_BOTTOM;
            }
            // Show desktop hides what belongs to the desktop too
            if !LEAVING.get() {
                p.flags.0 &= !SWP_HIDEWINDOW.0;
            }
        }
        WM_SHOWWINDOW if k == DOCK && w.0 == 0 && l.0 != 0 && !LEAVING.get() => return LRESULT(0),
        WM_WINDOWPOSCHANGED if k == DOCK && !LEAVING.get() && (*(l.0 as *const WINDOWPOS)).flags.0 & SWP_HIDEWINDOW.0 != 0 => {
            let _ = ShowWindowAsync(h, SW_SHOWNA);
        }
        // for tests: an ordinary window is brought back to the screen otherwise
        WM_WINDOWPOSCHANGING if framed && quiet() => {
            let p = &mut *(l.0 as *mut WINDOWPOS);
            if p.x > -AWAY / 2 {
                p.x -= AWAY;
            }
        }
        WM_NCCALCSIZE if framed => {
            if IsZoomed(h).as_bool() {
                // a rectangle, or a structure that begins with one
                let r = &mut *(l.0 as *mut RECT);
                let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
                *r = i.rcWork;
            }
            return LRESULT(0);
        }
        WM_NCHITTEST if framed => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let s = GetDpiForWindow(h) as f32 / 96.0;
            let (x, y) = ((l.0 & 0xffff) as i16 as i32 - r.left, (l.0 >> 16 & 0xffff) as i16 as i32 - r.top);
            let (w, ht, e) = (r.right - r.left, r.bottom - r.top, (6.0 * s) as i32);
            if !IsZoomed(h).as_bool() {
                let (a, b, c, d) = (x < e, y < e, x >= w - e, y >= ht - e);
                let t = match (a, b, c, d) {
                    (true, true, ..) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, _, true, true) => HTBOTTOMRIGHT,
                    (true, ..) => HTLEFT,
                    (_, true, ..) => HTTOP,
                    (_, _, true, _) => HTRIGHT,
                    (_, _, _, true) => HTBOTTOM,
                    _ => 0,
                };
                if t != 0 {
                    return LRESULT(t as isize);
                }
            }
            let bar = y < (win::BAR * s) as i32 && x < w - (win::BTNS * s) as i32;
            return LRESULT(if bar { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_NCACTIVATE if framed => return DefWindowProcW(h, m, w, LPARAM(-1)),
        WM_GETMINMAXINFO if framed => {
            let s = GetDpiForWindow(h) as f32 / 96.0;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (440.0 * s) as i32, y: (340.0 * s) as i32 };
            return LRESULT(0);
        }
        // Windows holds the thread while a window is moved or resized: a timer keeps it drawing
        WM_ENTERSIZEMOVE => {
            SetTimer(Some(h), T_MODAL, 10, None);
        }
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(h), T_MODAL);
        }
        WM_TIMER if w.0 == T_MODAL => {
            pump();
            frame();
            return LRESULT(0);
        }
        WM_SIZE if framed => {
            push();
            pump();
            frame();
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            push();
            pump();
            return LRESULT(0);
        }
        WM_CLOSE if k != MAIN => {
            push();
            return LRESULT(0);
        }
        WM_SYSKEYDOWN if framed && w.0 != VK_F4.0 as usize => {
            push();
            return LRESULT(0);
        }
        WM_SYSCHAR if framed => return LRESULT(0),
        WM_KEYDOWN | WM_CHAR | WM_ACTIVATE | WM_KILLFOCUS | WM_TIMER | WM_HOTKEY | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_CLOSE | WM_MOUSELEAVE | WM_CAPTURECHANGED => {
            push()
        }
        _ if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) || (WM_APP..WM_APP + 100).contains(&m) || (m >= 0xc000 && k == MAIN) => push(),
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

// hands what came in to the app, unless it's in the middle of something: then it waits in the queue
fn pump() {
    APP.with(|a| {
        let Ok(mut a) = a.try_borrow_mut() else {
            return;
        };
        let Some(app) = a.as_mut() else { return };
        while let Some(e) = Q.with(|q| q.borrow_mut().pop_front()) {
            app.on(e);
            app.work();
        }
    });
}

fn frame() -> bool {
    APP.with(|a| match a.try_borrow_mut() {
        Ok(mut a) => a.as_mut().is_some_and(|a| a.frame()),
        _ => false,
    })
}

// for the drop target, which Windows calls on its own time
pub fn with<T>(h: HWND, f: impl FnOnce(&mut Cx, &mut Dock) -> T) -> Option<T> {
    APP.with(|a| {
        a.try_borrow_mut().ok().and_then(|mut a| {
            a.as_mut().and_then(|a| {
                let i = a.docks.iter().position(|d| d.surf.h == h)?;
                a.cx.cfg.turn(i);
                a.docks[i].on = true;
                Some(f(&mut a.cx, &mut a.docks[i]))
            })
        })
    })
}

impl App {
    fn tray(&self, how: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let mut d = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.main,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: self.icons[0],
                ..Default::default()
            };
            for (a, b) in d.szTip.iter_mut().zip("DockDesk".encode_utf16()) {
                *a = b;
            }
            let _ = Shell_NotifyIconW(how, &d);
        }
    }

    // the icon follows the background: its style, its color and the secondary one
    fn redraw_badge(&mut self) {
        let k = badge::Skin::of(&self.cx.cfg);
        let sig = format!("{} {} {} {:?}", k.mode, k.color, k.op, k.acc);
        unsafe {
            let (small, big) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CXICON).max(48));
            if sig != self.badge {
                let new = [badge::hicon(small, &k), badge::hicon(big, &k)].map(|i| i.unwrap_or_default());
                let old = std::mem::replace(&mut self.icons, new);
                let first = std::mem::replace(&mut self.badge, sig).is_empty();
                if !quiet() {
                    self.tray(if first { NIM_ADD } else { NIM_MODIFY });
                }
                self.dress();
                for i in old.into_iter().filter(|i| !i.is_invalid()) {
                    let _ = DestroyIcon(i);
                }
            }
        }
    }
    fn dress(&self) {
        let wins = [self.sets.as_ref().map(|s| s.win.surf.h), self.tasks.as_ref().map(|t| t.win.surf.h)];
        for h in wins.into_iter().flatten() {
            for (i, k) in self.icons.iter().enumerate() {
                unsafe { SendMessageW(h, WM_SETICON, Some(WPARAM(i)), Some(LPARAM(k.0 as isize))) };
            }
        }
    }

    fn hotkey(&self) {
        let c = &self.cx.cfg;
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            if c.key_vk != 0 {
                if let Err(e) = RegisterHotKey(Some(self.main), 1, HOT_KEY_MODIFIERS(c.key_mod) | MOD_NOREPEAT, c.key_vk) {
                    log(&format!("shortcut {}: {e}", c.key));
                }
            }
        }
    }

    fn after(&self, t: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.main), t, ms, None);
        }
    }

    fn begin(&mut self) {
        if !self.begun || !self.listed || self.docks.iter().any(|d| d.ready) {
            return;
        }
        if self.docks.iter().any(|d| unsafe { !IsWindow(Some(d.surf.h)).as_bool() }) {
            again("Explorer went away before the start");
        }
        desk::icons(false, true);
        // the big entrance is for when Windows starts, any other time it fades in
        let anim = self.cx.cfg.intro && age() < 150.0 && std::env::args().all(|a| a != "--again");
        for i in 0..self.docks.len() {
            self.cx.cfg.turn(i);
            self.docks[i].enter(&mut self.cx, anim);
        }
        self.live[0] = true;
    }

    // puts each icon in the dock it belongs to, new ones in the first
    fn sync(&mut self) {
        let cx = &mut self.cx;
        cx.cfg.turn(0);
        for e in &cx.ents {
            if !(0..cx.cfg.docks.len()).any(|i| cx.cfg.dock(i).has(&e.key)) {
                let t = if self.docks[0].ready { cx.cfg.d.tab } else { 0 };
                cx.cfg.d.tabs[t].items.push(e.key.clone());
                cx.dirty = true;
            }
        }
        for i in 0..self.docks.len() {
            cx.cfg.turn(i);
            self.docks[i].sync(cx);
        }
        self.live[0] = true;
    }

    fn cover(&mut self, p: desk::Pic, show: bool) {
        let v = desk::screen();
        let (w, h) = (v.right - v.left, v.bottom - v.top - 1);
        self.uncover();
        let st = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let g = self.cx.g.clone();
        let made = window(VEIL, WS_POPUP, st, v.left, v.top, w, h, desk::progman()).and_then(|q| {
            let mut s = g.surf(q, w as u32, h as u32, false)?;
            s.begin(&g, 1.0)?;
            if let Some(b) = g.bmp_from(p.w, p.h, &p.px) {
                s.pen(&g, || g.bmp(&b, gfx::r(0.0, 0.0, p.w as f32, p.h as f32), 1.0));
            }
            s.show();
            unsafe {
                let _ = ShowWindow(q, SW_SHOWNA);
                let _ = SetWindowPos(q, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            Ok(s)
        });
        match made {
            Ok(surf) => self.veil = Some(Veil { surf, show, t: 0.0, k: anim::Sp { x: 1.0, v: 0.0, to: 1.0 }, done: false }),
            Err(e) => {
                log(&format!("veil: {e}"));
                desk::toggle(show);
            }
        }
        self.live[0] = true;
    }
    fn uncover(&mut self) {
        if let Some(v) = self.veil.take() {
            if !v.done {
                desk::toggle(v.show);
            }
            shut(v.surf.h);
        }
    }

    fn new_dock(&mut self) {
        let cx = &mut self.cx;
        let n = cx.cfg.docks.len();
        let d = cfg::Dk { title: format!("Dock {}", n + 1), title_on: cx.cfg.d.title_on, cols: 4.0, rows: 1.0, fit: true, ..Default::default() };
        cx.cfg.docks.push(d);
        cx.cfg.turn(n);
        match Dock::new(cx) {
            Ok(mut d) => {
                drag::accept(d.surf.h);
                d.enter(cx, false);
                self.docks.push(d);
                self.cur = n;
                if let Some(s) = &mut self.sets {
                    s.dock = n;
                }
            }
            Err(e) => {
                log(&format!("dock: {e}"));
                cx.cfg.turn(0);
                cx.cfg.docks.pop();
            }
        }
        cx.dirty = true;
        self.live = [true; 4];
    }

    // its icons go to another one
    fn del_dock(&mut self, i: usize) {
        let cx = &mut self.cx;
        if cx.cfg.docks.len() < 2 || i >= cx.cfg.docks.len() {
            return;
        }
        cx.cfg.turn(if i == 0 { 1 } else { 0 });
        let mut d = cx.cfg.docks.remove(i);
        if cx.cfg.at > i {
            cx.cfg.at -= 1;
        }
        let from = cx.cfg.d.groups.iter().map(|g| g.id).max().unwrap_or(0);
        for g in &mut d.groups {
            let was = format!("group:{}", g.id);
            g.id += from;
            for t in &mut d.tabs {
                t.items.iter_mut().filter(|k| **k == was).for_each(|k| *k = format!("GROUP:{}", g.id));
            }
        }
        let t = cx.cfg.d.tab;
        for k in d.tabs.into_iter().flat_map(|t| t.items) {
            cx.cfg.d.tabs[t].items.push(k.replacen("GROUP:", "group:", 1));
        }
        cx.cfg.d.groups.extend(d.groups);
        let q = self.docks.remove(i);
        unsafe {
            let _ = windows::Win32::System::Ole::RevokeDragDrop(q.surf.h);
        }
        shut(q.surf.h);
        (self.cur, self.asked) = (0, 0);
        cx.dirty = true;
        self.sync();
        self.live = [true; 4];
    }

    fn to_dock(&mut self, k: &str, to: usize, at: Option<(i32, i32)>) {
        let cx = &mut self.cx;
        let Some(from) = (0..cx.cfg.docks.len()).find(|i| cx.cfg.dock(*i).has(k)) else {
            return;
        };
        if to == from || to >= self.docks.len() {
            return;
        }
        cx.cfg.turn(from);
        let mut key = k.to_string();
        let mut g = cx.cfg.d.group(k).cloned();
        cx.cfg.d.drop(k);
        cx.cfg.d.tidy();
        if let Some(g) = &g {
            cx.cfg.d.groups.retain(|x| x.id != g.id);
        }
        cx.cfg.turn(to);
        if let Some(mut g) = g.take() {
            g.id = cx.cfg.d.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
            key = format!("group:{}", g.id);
            cx.cfg.d.groups.push(g);
        }
        self.docks[to].land(cx, &key, at);
        cx.dirty = true;
        self.sync();
    }

    fn popup(&mut self, es: Vec<Entry>) {
        if es.is_empty() {
            return;
        }
        if let Some(m) = self.menu.take() {
            unsafe {
                let _ = DestroyWindow(m.surf.h);
            }
        }
        match Menu::new(&self.cx, es, mouse()) {
            Ok(m) => self.menu = Some(m),
            Err(e) => log(&format!("menu: {e}")),
        }
        self.asked = self.cur;
        self.live[1] = true;
        cursor(IDC_ARROW);
    }

    fn on(&mut self, e: Ev) {
        if quiet() && (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&e.m) {
            let mut p = POINT { x: (e.l & 0xffff) as i16 as i32, y: (e.l >> 16 & 0xffff) as i16 as i32 };
            unsafe {
                let _ = ClientToScreen(HWND(e.h as _), &mut p);
            }
            AT.set(POINT { x: p.x + AWAY, y: p.y });
        }
        let cx = &mut self.cx;
        match e.k {
            MAIN => self.on_main(e),
            DOCK => {
                let Some(i) = self.docks.iter().position(|d| d.surf.h.0 as isize == e.h) else {
                    return;
                };
                cx.cfg.turn(i);
                self.cur = i;
                let d = &mut self.docks[i];
                d.on = true;
                match e.m {
                    WM_MOUSEMOVE => d.mouse(cx, e.l),
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => d.down(cx, e.l, e.m == WM_LBUTTONDBLCLK),
                    WM_LBUTTONUP => d.up(cx),
                    WM_RBUTTONUP => {
                        let m = d.menu(cx, e.l);
                        self.popup(m);
                    }
                    WM_MOUSEWHEEL => d.wheel(cx, (e.w >> 16 & 0xffff) as i16 as f32 / 120.0),
                    WM_MOUSEHWHEEL => d.wheel(cx, (e.w >> 16 & 0xffff) as i16 as f32 / -120.0),
                    WM_MOUSELEAVE => d.leave(),
                    WM_KEYDOWN => d.key(cx, e.w as u32),
                    WM_CHAR => {
                        if let Some(c) = char::from_u32(e.w as u32) {
                            d.char(cx, c);
                        }
                    }
                    WM_KILLFOCUS => d.finish(cx, true),
                    WM_CLOSE => cx.out.push(Cmd::Quit),
                    _ => {}
                }
                let d = &self.docks[i];
                if e.m == WM_MOUSEMOVE || e.m == WM_LBUTTONUP {
                    cursor(d.cursor());
                }
            }
            MENU => {
                if let Some(m) = self.menu.as_mut().filter(|m| m.surf.h.0 as isize == e.h) {
                    self.cur = self.asked;
                    m.event(cx, e.m, e.w, e.l);
                    self.live[1] = true;
                }
            }
            SETS => {
                if e.m == WM_CLOSE {
                    if let Some(s) = self.sets.take() {
                        unsafe {
                            let _ = DestroyWindow(s.win.surf.h);
                        }
                    }
                } else if let Some(s) = &mut self.sets {
                    // a click is drawn before the next one is looked at
                    if s.win.ui.rel && e.m == WM_LBUTTONDOWN {
                        s.frame(cx, 0.001);
                    }
                    s.win.event(&cx.g, e.m, e.w, e.l);
                    self.live[2] = true;
                }
            }
            TASKS => {
                if e.m == WM_CLOSE {
                    if let Some(t) = self.tasks.take() {
                        unsafe {
                            let _ = DestroyWindow(t.win.surf.h);
                        }
                    }
                } else if let Some(t) = &mut self.tasks {
                    if t.win.ui.rel && e.m == WM_LBUTTONDOWN {
                        t.frame(cx, 0.001);
                    }
                    t.win.event(&cx.g, e.m, e.w, e.l);
                    self.live[3] = true;
                }
            }
            _ => {}
        }
    }

    fn on_main(&mut self, e: Ev) {
        let reborn = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        match e.m {
            m if m == reborn => {
                if self.docks.iter().any(|d| d.ready && unsafe { !IsWindow(Some(d.surf.h)).as_bool() }) {
                    again("Explorer restarted");
                }
                self.tray(NIM_ADD);
            }
            WM_WAKE => {
                while let Ok(m) = self.rx.try_recv() {
                    self.got(m);
                }
            }
            WM_LIST => self.after(T_LIST, 120),
            WM_DROP => self.after(T_LIST, 250),
            WM_HOTKEY => self.cx.out.push(Cmd::Settings),
            WM_TRAY => match e.l as u32 {
                WM_LBUTTONUP => self.cx.out.push(Cmd::Settings),
                WM_RBUTTONUP => {
                    let n = Entry::new;
                    let hide = if self.hidden { n("Show the dock", "\u{E7B3}", Cmd::Hide) } else { n("Hide the dock", "\u{ED1A}", Cmd::Hide) };
                    self.popup(vec![
                        n("Settings", "\u{E713}", Cmd::Settings),
                        n("Task Manager", "\u{E9D9}", Cmd::Tasks),
                        hide,
                        Entry::line(),
                        n("Quit", "\u{E711}", Cmd::Quit),
                    ]);
                }
                _ => {}
            },
            // another start of the program with a wish
            WM_ASK => self.cx.out.push(match e.w {
                1 => Cmd::Tasks,
                2 => Cmd::Replay,
                3 => Cmd::Quit,
                4 => Cmd::Hide,
                _ => Cmd::Settings,
            }),
            WM_DISPLAYCHANGE => {
                self.uncover();
                for i in 0..self.docks.len() {
                    self.cx.cfg.turn(i);
                    self.docks[i].rescreen(&mut self.cx);
                }
                self.live[0] = true;
                self.after(T_WALL, 300);
            }
            WM_SETTINGCHANGE => {
                self.after(T_WALL, 300);
                self.wallpaper();
            }
            WM_WALLP => self.wallpaper(),
            WM_VEIL => {
                let p = unsafe { Box::from_raw(e.w as *mut desk::Pic) };
                self.cover(*p, e.l != 0);
            }
            WM_TIMER => {
                unsafe {
                    let _ = KillTimer(Some(self.main), e.w);
                }
                match e.w {
                    T_START => {
                        self.begun = true;
                        self.begin();
                    }
                    T_WALL => {
                        self.wallpaper();
                        for i in 0..self.docks.len() {
                            if self.docks[i].ready && !self.hidden {
                                self.cx.cfg.turn(i);
                                self.docks[i].settle(&mut self.cx);
                                desk::icons(false, false);
                            }
                        }
                        self.redraw_badge();
                        self.live = [true; 4];
                    }
                    T_BADGE => self.redraw_badge(),
                    T_WATCH => {
                        let mut any = false;
                        for i in 0..self.docks.len() {
                            self.cx.cfg.turn(i);
                            any |= self.docks[i].watch(&self.cx);
                        }
                        if any {
                            self.after(T_WATCH, 40);
                        }
                    }
                    T_QUIT => unsafe { PostQuitMessage(0) },
                    T_SAVE => self.cx.cfg.save(),
                    T_LIST => {
                        let _ = self.cx.jobs.send(Job::List);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn got(&mut self, m: Msg) {
        match m {
            Msg::List(l) => {
                for e in &l {
                    if !self.cx.ents.iter().any(|x| x.key == e.key) {
                        // the file behind a name can be another one now
                        self.cx.pics.remove(&e.key);
                    }
                }
                self.cx.ents = l;
                self.sync();
                if !self.listed {
                    self.listed = true;
                    self.begin();
                }
            }
            Msg::Icon(k, px, w, h, b) => {
                self.cx.asked.remove(&(k.clone(), px));
                if w > 0 {
                    if let Some(p) = self.cx.g.bmp_from(w, h, &b) {
                        self.cx.pics.insert(k, (p, px));
                    }
                    self.live[0] = true;
                    self.live[3] = true;
                }
            }
            Msg::Wall(w) => {
                let sig = w.sig.clone();
                match desk::wall_make(&self.cx.g, *w) {
                    Ok(b) => {
                        self.sig = sig;
                        self.cx.wall_was = self.cx.wall.replace(b);
                        self.cx.wall_t = 0.0;
                    }
                    Err(e) => log(&format!("wallpaper: {e}")),
                }
                self.live = [true; 4];
            }
            Msg::Later => self.after(T_WALL, 120),
            Msg::Procs(s) => {
                if let Some(t) = &mut self.tasks {
                    t.take(s);
                    self.live[3] = true;
                }
            }
        }
    }

    fn wallpaper(&self) {
        let _ = self.cx.jobs.send(Job::Wall(self.sig.clone()));
    }

    // what the windows asked for
    fn work(&mut self) {
        if let Some(m) = self.cx.menu.take() {
            self.popup(m);
        }
        for c in std::mem::take(&mut self.cx.out) {
            self.run(c);
        }
        if std::mem::take(&mut self.cx.dirty) {
            self.after(T_SAVE, 600);
            self.after(T_BADGE, 90);
        }
    }

    fn run(&mut self, c: Cmd) {
        self.cur = self.cur.min(self.docks.len() - 1);
        self.cx.cfg.turn(self.cur);
        let (cx, d) = (&mut self.cx, &mut self.docks[self.cur]);
        self.live[0] = true;
        match c {
            Cmd::Nothing => {}
            Cmd::Settings => {
                if self.sets.is_none() {
                    match Settings::new(cx) {
                        Ok(s) => self.sets = Some(s),
                        Err(e) => return log(&format!("settings: {e}")),
                    }
                }
                self.live[2] = true;
                self.sets.as_mut().unwrap().frame(&mut self.cx, 0.016);
                self.dress();
                self.sets.as_ref().unwrap().win.show();
            }
            Cmd::Tasks if !cx.cfg.own_tasks => desk::sys_tasks(),
            Cmd::Tasks => {
                if self.tasks.is_none() {
                    match Tasks::new(cx, self.tx.clone()) {
                        Ok(t) => self.tasks = Some(t),
                        Err(e) => return log(&format!("tasks: {e}")),
                    }
                }
                self.live[3] = true;
                self.tasks.as_mut().unwrap().frame(&mut self.cx, 0.016);
                self.dress();
                self.tasks.as_ref().unwrap().win.show();
            }
            Cmd::Quit => {
                self.docks.iter_mut().for_each(|d| d.show(false));
                self.tray(NIM_DELETE);
                self.cx.cfg.save();
                desk::icons(true, true);
                self.after(T_QUIT, 1300);
            }
            Cmd::Hide => {
                self.hidden = !self.hidden;
                self.docks.iter_mut().for_each(|d| d.show(!self.hidden));
                desk::icons(self.hidden, true);
            }
            Cmd::Changed => {
                for (i, d) in self.docks.iter_mut().enumerate() {
                    cx.cfg.turn(i);
                    d.settle(cx);
                }
                cx.dirty = true;
                self.live = [true; 4];
                if self.auto != self.cx.cfg.auto {
                    self.auto = self.cx.cfg.auto;
                }
                self.hotkey();
            }
            Cmd::Replay => {
                if std::mem::take(&mut self.hidden) {
                    desk::icons(false, true);
                }
                for (i, d) in self.docks.iter_mut().enumerate() {
                    cx.cfg.turn(i);
                    d.enter(cx, true);
                }
            }
            Cmd::Sync => self.sync(),
            Cmd::NewDock => self.new_dock(),
            Cmd::DelDock(i) => self.del_dock(i),
            Cmd::ToDock(k, i) => self.to_dock(&k, i, None),
            Cmd::Land(k, h, x, y) => {
                if let Some(i) = self.docks.iter().position(|d| d.surf.h.0 as isize == h) {
                    self.to_dock(&k, i, Some((x, y)));
                }
            }
            Cmd::Unfold(k) => d.unfold(cx, &k),
            Cmd::Ungroup(k) => {
                d.fold();
                d.ungroup(cx, &k);
            }
            Cmd::Eject(k) => d.eject(cx, &k),
            Cmd::Wear(i) => {
                if let Some(s) = cx.cfg.profs.get(i).map(|p| p.set.clone()) {
                    cx.cfg.wear(&s);
                    self.run(Cmd::Changed);
                }
            }
            Cmd::Refresh => {
                cx.pics.clear();
                cx.asked.clear();
                self.after(T_LIST, 1);
            }
            Cmd::NewFolder => {
                if let Some(k) = desk::new_folder() {
                    let name = k.rsplit('\\').next().unwrap_or("").to_string();
                    cx.ents.push(Ent { key: k.clone(), name });
                    let t = cx.cfg.d.tab;
                    cx.cfg.d.tabs[t].items.push(k.clone());
                    d.sync(cx);
                    d.start(cx, What::Item(k));
                }
            }
            Cmd::EmptyBin => desk::empty_bin(),
            Cmd::NewTab => d.new_tab(cx),
            Cmd::DelTab(i) => d.del_tab(cx, i),
            Cmd::MoveTab(a, b) => d.move_tab(cx, a, b),
            Cmd::Rename(w) => d.start(cx, w),
            Cmd::ToTab(k, i) => d.to_tab(cx, &k, i),
            Cmd::Flag(f) => {
                let v = match f {
                    Flag::Title => &mut cx.cfg.d.title_on,
                    Flag::Tabs => &mut cx.cfg.d.tabs_on,
                    Flag::TabsHide => &mut cx.cfg.d.tabs_hide,
                    Flag::Outline => &mut cx.cfg.looks[cx.cfg.mode].line,
                    Flag::Fit => &mut cx.cfg.d.fit,
                    Flag::Labels => &mut cx.cfg.labels,
                    Flag::Lock => &mut cx.cfg.locked,
                };
                *v = !*v;
                self.run(Cmd::Changed);
            }
            Cmd::Mode(m) => {
                cx.cfg.mode = m;
                cx.dirty = true;
                self.live = [true; 4];
            }
            Cmd::Open(k, admin) => desk::open(k, admin),
            Cmd::Reveal(k) => desk::reveal(k),
            Cmd::Copy(k) => desk::copy(&k),
            Cmd::Delete(k) => desk::bin(k),
            Cmd::Props(k) => desk::props(k),
            Cmd::DragOut(k) => {
                let h = d.surf.h;
                LATER.with(|l| l.borrow_mut().push(Box::new(move || drag::out(h, &k))));
            }
            Cmd::Kill(p) => desk::go(move || procs::kill(p, true)),
        }
    }

    fn frame(&mut self) -> bool {
        let now = Instant::now();
        let dt = self.last.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32().min(0.05));
        // frames are shown at an even pace even when the clock says a bit more or less
        if self.last.is_none() || (dt / self.last_dt - 1.0).abs() > 0.6 {
            self.last_dt = dt;
        } else {
            self.last_dt += (dt - self.last_dt) * 0.08;
        }
        let dt = self.last_dt * self.cx.cfg.speed.clamp(0.2, 4.0);
        let cx = &mut self.cx;
        let was = std::mem::take(&mut self.live);
        if cx.wall_t < 1.0 {
            cx.wall_t = (cx.wall_t + dt * 5.0).min(1.0);
            self.live[0] = true;
            if cx.wall_t >= 1.0 {
                cx.wall_was = None;
            }
        }
        let mut typing = false;
        for (i, d) in self.docks.iter_mut().enumerate() {
            if was[0] || d.on {
                cx.cfg.turn(i);
                let had = d.open();
                d.on = d.frame(cx, dt);
                if d.open() && !had {
                    unsafe { SetTimer(Some(self.main), T_WATCH, 200, None) };
                }
            }
            typing |= d.typing();
        }
        TYPING.set(typing);
        let mut veiled = false;
        if let Some(v) = &mut self.veil {
            v.t += dt.min(0.02);
            veiled = true;
            if v.t > 0.05 && !v.done {
                v.done = true;
                desk::toggle(v.show);
            }
            // Explorer needs a while to draw its icons again
            if v.t > if v.show { 0.45 } else { 0.18 } {
                v.k.to = 0.0;
                veiled = v.k.step(dt, 9.0);
                v.surf.fade(v.k.x.clamp(0.0, 1.0));
            }
            if !veiled {
                self.uncover();
            }
        }
        let cx = &mut self.cx;
        if was[1] {
            if let Some(m) = &mut self.menu {
                self.live[1] = m.frame(cx, dt);
                if m.over() {
                    unsafe {
                        let _ = DestroyWindow(m.surf.h);
                    }
                    self.menu = None;
                }
            }
        }
        if was[2] {
            if let Some(s) = &mut self.sets {
                self.live[2] |= s.frame(cx, dt);
            }
        }
        if was[3] {
            if let Some(t) = &mut self.tasks {
                self.live[3] |= t.frame(cx, dt);
            }
        }
        self.work();
        let on = veiled || self.live.iter().any(|l| *l) || self.docks.iter().any(|d| d.on);
        self.last = on.then_some(now);
        on
    }
}

// takes one of the windows on the desktop away
fn shut(h: HWND) {
    LEAVING.set(true);
    unsafe {
        let _ = DestroyWindow(h);
    }
    LEAVING.set(false);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a == s);
    if let Some(i) = args.iter().position(|a| a == "--kill") {
        let pids = args.get(i + 1).map_or(vec![], |l| l.split(',').filter_map(|p| p.parse().ok()).collect());
        return procs::kill(pids, false);
    }
    if let Some(i) = args.iter().position(|a| a == "--icons") {
        return badge::files(std::path::Path::new(args.get(i + 1).map_or(".", |s| s)));
    }
    unsafe {
        let m = CreateMutexW(None, false, if quiet() { w!("Local\\DockDeskTest") } else { w!("Local\\DockDeskOne") }).unwrap_or_default();
        // the one before may still be on its way out
        let r = WaitForSingleObject(m, if has("--again") { 5000 } else { 0 });
        if r == WAIT_TIMEOUT {
            let wish = if has("--tasks") {
                1
            } else if has("--replay") {
                2
            } else if has("--quit") {
                3
            } else if has("--hide") {
                4
            } else {
                0
            };
            if let Ok(h) = FindWindowW(if quiet() { w!("DockDeskTest") } else { w!("DockDeskWindow") }, w!("DockDeskMain")) {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                let _ = AllowSetForegroundWindow(pid);
                let _ = PostMessageW(Some(h), WM_ASK, WPARAM(wish), LPARAM(0));
            }
            return;
        }
    }
    if has("--quit") {
        return;
    }
    std::panic::set_hook(Box::new(|p| {
        log(&format!("{p}"));
        desk::icons_now(true, false);
    }));
    if let Err(e) = start() {
        log(&format!("start: {e}"));
        desk::icons_now(true, false);
    }
}

// how long ago this user's desktop came up, in seconds
fn age() -> f32 {
    unsafe {
        let Some(h) = desk::progman() else { return 0.0 };
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 999.0;
        };
        let (mut a, mut b, mut c, mut d) = Default::default();
        let ok = GetProcessTimes(p, &mut a, &mut b, &mut c, &mut d);
        let _ = CloseHandle(p);
        if ok.is_err() {
            return 999.0;
        }
        let t = windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime();
        let n = |f: FILETIME| (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64;
        (n(t) - n(a)) as f32 / 1e7
    }
}

fn start() -> Result<()> {
    unsafe { OleInitialize(None)? };
    // at logon this can be up before the desktop is
    for _ in 0..240 {
        if desk::progman().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let old = desk::reg_str(windows::Win32::System::Registry::HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "Nook").is_some();
    let first = !cfg::dir().join("config.json").exists();
    let cfg = Cfg::load();
    if first || old {
        desk::autostart(cfg.auto);
    }
    let main = window(MAIN, WS_POPUP, WS_EX_TOOLWINDOW, 0, 0, 0, 0, None)?;
    MAIN_H.store(main.0 as isize, Relaxed);
    let (tx, rx) = channel();
    let jobs = desk::worker(tx.clone());
    let _ = jobs.send(Job::List);
    let g = Rc::new(Gfx::new()?);
    let (mut sig, mut wall) = (String::new(), None);
    match desk::wall_load("") {
        Ok(w) => {
            sig = w.sig.clone();
            wall = desk::wall_make(&g, w).ok();
        }
        Err(e) => log(&format!("wallpaper: {e}")),
    }
    let mut cx = Cx { cfg, g, wall, wall_was: None, wall_t: 1.0, ents: vec![], pics: HashMap::new(), asked: HashSet::new(), jobs, out: vec![], menu: None, dirty: false };
    let mut docks = vec![];
    for i in 0..cx.cfg.docks.len() {
        cx.cfg.turn(i);
        let d = Dock::new(&cx)?;
        drag::accept(d.surf.h);
        docks.push(d);
    }
    let auto = cx.cfg.auto;
    let mut app = App {
        cx,
        main,
        docks,
        cur: 0,
        asked: 0,
        veil: None,
        sig,
        badge: String::new(),
        icons: [HICON::default(); 2],
        last_dt: 1.0 / 60.0,
        menu: None,
        sets: None,
        tasks: None,
        tx,
        rx,
        live: [false; 4],
        last: None,
        begun: false,
        listed: false,
        hidden: false,
        auto,
    };
    app.redraw_badge();
    if !quiet() {
        app.hotkey();
    }
    let wait = if age() < 150.0 && app.cx.cfg.intro { app.cx.cfg.delay * 1000.0 } else { 150.0 };
    app.after(T_START, wait.max(10.0) as u32);
    desk_events(main);
    APP.with(|a| *a.borrow_mut() = Some(app));

    let mut m = MSG::default();
    unsafe {
        loop {
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
                pump();
                for f in LATER.with(|l| std::mem::take(&mut *l.borrow_mut())) {
                    f();
                }
            }
            if frame() {
                let t = Instant::now();
                let _ = DwmFlush();
                // with the screen off this doesn't wait
                if t.elapsed() < Duration::from_micros(300) {
                    std::thread::sleep(Duration::from_millis(4));
                }
            } else if Q.with(|q| q.borrow().is_empty()) {
                let _ = WaitMessage();
            }
        }
    }
}

// files that come, go or change on the desktop
fn desk_events(h: HWND) {
    unsafe {
        let ids: Vec<_> = [&FOLDERID_Desktop, &FOLDERID_PublicDesktop]
            .iter()
            .filter_map(|f| {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(desk::folder(f).as_os_str()), None::<&windows::Win32::System::Com::IBindCtx>, &mut id, 0, None).ok()?;
                Some(SHChangeNotifyEntry { pidl: id, fRecursive: false.into() })
            })
            .collect();
        let what = SHCNE_CREATE.0
            | SHCNE_DELETE.0
            | SHCNE_MKDIR.0
            | SHCNE_RMDIR.0
            | SHCNE_RENAMEITEM.0
            | SHCNE_RENAMEFOLDER.0
            | SHCNE_UPDATEITEM.0
            | SHCNE_UPDATEDIR.0
            | SHCNE_ASSOCCHANGED.0;
        SHChangeNotifyRegister(h, SHCNRF_SOURCE(SHCNRF_ShellLevel.0 | SHCNRF_InterruptLevel.0), what as i32, WM_LIST, ids.len() as i32, ids.as_ptr());
    }
    // the shell doesn't tell about files made by programs that don't tell it
    std::thread::spawn(|| unsafe {
        use windows::Win32::Storage::FileSystem::*;
        let hs: Vec<HANDLE> = [&FOLDERID_Desktop, &FOLDERID_PublicDesktop]
            .iter()
            .filter_map(|f| {
                FindFirstChangeNotificationW(&HSTRING::from(desk::folder(f).as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME).ok()
            })
            .collect();
        while !hs.is_empty() {
            let i = WaitForMultipleObjects(&hs, false, INFINITE).0 as usize;
            if i >= hs.len() || FindNextChangeNotification(hs[i]).is_err() {
                break;
            }
            post(WM_LIST, 0, 0);
        }
    });
    // the wallpaper: its setting, and the copy Windows makes of it
    std::thread::spawn(|| unsafe {
        use windows::Win32::Storage::FileSystem::*;
        use windows::Win32::System::Registry::*;
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\Desktop"), None, KEY_NOTIFY, &mut key).is_err() {
            return;
        }
        let Ok(ev) = CreateEventW(None, false, false, None) else {
            return;
        };
        let dir = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("Microsoft\\Windows\\Themes");
        let mut hs = vec![ev];
        hs.extend(FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME).ok());
        let ask = || RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(ev), true);
        let _ = ask();
        loop {
            match WaitForMultipleObjects(&hs, false, INFINITE).0 {
                0 => {
                    let _ = ask();
                }
                1 if FindNextChangeNotification(hs[1]).is_ok() => {}
                _ => break,
            }
            post(WM_WALLP, 0, 0);
        }
    });
}
