#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod anim;
mod cfg;
mod desk;
mod dock;
mod drag;
mod gfx;
mod menu;
mod procs;
mod settings;
mod tasks;
mod ui;
mod win;

use cfg::Cfg;
use desk::{Job, Msg};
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

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
pub const WM_LIST: u32 = WM_APP + 3;
const WM_ASK: u32 = WM_APP + 4;
pub const WM_DROP: u32 = WM_APP + 5;

const T_START: usize = 1;
const T_WALL: usize = 2;
const T_QUIT: usize = 3;
const T_SAVE: usize = 4;
const T_LIST: usize = 5;
const T_MODAL: usize = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag {
    Title,
    Tabs,
    Labels,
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
    Fit,
    Refresh,
    NewFolder,
    EmptyBin,
    NewTab,
    DelTab(usize),
    MoveTab(usize, usize),
    Rename(What),
    ToTab(String, usize),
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

struct App {
    cx: Cx,
    main: HWND,
    dock: Dock,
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
// for tests: with NOOK_DIR set everything stays off the screen, beside one that's in use, with settings of its own
pub fn quiet() -> bool {
    static Q: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *Q.get_or_init(|| std::env::var("NOOK_DIR").is_ok())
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
        let class = if quiet() { w!("NookTest") } else { w!("NookWindow") };
        let (x, owner) = if quiet() { (x - AWAY, None) } else { (x, owner) };
        let inst = GetModuleHandleW(None)?;
        let icon = LoadIconW(Some(inst.into()), PCWSTR(1 as _)).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, hIcon: icon, ..Default::default() });
        let name = if kind == MAIN { w!("NookMain") } else { w!("Nook") };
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
        WM_WINDOWPOSCHANGING if k == DOCK => {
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
        let Ok(mut a) = a.try_borrow_mut() else { return };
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
pub fn with<T>(f: impl FnOnce(&mut Cx, &mut Dock) -> T) -> Option<T> {
    APP.with(|a| {
        a.try_borrow_mut().ok().and_then(|mut a| {
            a.as_mut().map(|a| {
                a.live[0] = true;
                f(&mut a.cx, &mut a.dock)
            })
        })
    })
}

impl App {
    fn tray(&self, how: NOTIFY_ICON_MESSAGE) {
        unsafe {
            let icon = GetModuleHandleW(None)
                .ok()
                .and_then(|i| LoadImageW(Some(i.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_SHARED).ok());
            let mut d = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.main,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: icon.map_or(HICON::default(), |i| HICON(i.0)),
                ..Default::default()
            };
            for (a, b) in d.szTip.iter_mut().zip("Nook".encode_utf16()) {
                *a = b;
            }
            let _ = Shell_NotifyIconW(how, &d);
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
        if !self.begun || !self.listed || self.dock.ready {
            return;
        }
        if unsafe { !IsWindow(Some(self.dock.surf.h)).as_bool() } {
            again("Explorer went away before the start");
        }
        desk::icons(false, true);
        let anim = self.cx.cfg.intro && std::env::args().all(|a| a != "--again");
        self.dock.enter(&mut self.cx, anim);
        self.live[0] = true;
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
                let d = &mut self.dock;
                self.live[0] = true;
                match e.m {
                    WM_MOUSEMOVE => d.mouse(cx, e.l),
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => d.down(cx, e.l, e.m == WM_LBUTTONDBLCLK),
                    WM_LBUTTONUP => d.up(cx),
                    WM_RBUTTONUP => {
                        let m = d.menu(cx, e.l);
                        self.popup(m);
                    }
                    WM_MOUSEWHEEL => d.wheel(cx, (e.w >> 16 & 0xffff) as i16 as f32 / 120.0),
                    WM_MOUSELEAVE => d.leave(),
                    WM_KEYDOWN => d.key(cx, e.w as u32),
                    WM_CHAR => {
                        if let Some(c) = char::from_u32(e.w as u32) {
                            d.char(cx, c);
                        }
                    }
                    WM_KILLFOCUS => d.finish(cx, true),
                    WM_CLOSE => self.cx.out.push(Cmd::Quit),
                    _ => {}
                }
                let d = &self.dock;
                if e.m == WM_MOUSEMOVE || e.m == WM_LBUTTONUP {
                    cursor(d.cursor());
                }
            }
            MENU => {
                if let Some(m) = self.menu.as_mut().filter(|m| m.surf.h.0 as isize == e.h) {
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
                if self.dock.ready && unsafe { !IsWindow(Some(self.dock.surf.h)).as_bool() } {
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
                self.dock.rescreen(&mut self.cx);
                self.live[0] = true;
                self.after(T_WALL, 400);
            }
            WM_SETTINGCHANGE => self.after(T_WALL, 350),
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
                        self.cx.wall = desk::wall(&self.cx.g).ok();
                        if self.dock.ready && !self.hidden {
                            self.dock.settle(&mut self.cx);
                            desk::icons(false, false);
                        }
                        self.live = [true; 4];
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
                self.dock.sync(&mut self.cx, l);
                self.live[0] = true;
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
            Msg::Procs(s) => {
                if let Some(t) = &mut self.tasks {
                    t.take(s);
                    self.live[3] = true;
                }
            }
        }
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
        }
    }

    fn run(&mut self, c: Cmd) {
        let (cx, d) = (&mut self.cx, &mut self.dock);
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
                self.tasks.as_ref().unwrap().win.show();
            }
            Cmd::Quit => {
                d.show(false);
                self.tray(NIM_DELETE);
                self.cx.cfg.save();
                desk::icons(true, true);
                self.after(T_QUIT, 800);
            }
            Cmd::Hide => {
                self.hidden = !self.hidden;
                d.show(!self.hidden);
                desk::icons(self.hidden, true);
            }
            Cmd::Changed => {
                d.settle(cx);
                cx.dirty = true;
                self.live = [true; 4];
                if self.auto != self.cx.cfg.auto {
                    self.auto = self.cx.cfg.auto;
                }
                self.hotkey();
            }
            Cmd::Replay => {
                self.hidden = false;
                d.enter(cx, true);
            }
            Cmd::Fit => d.show_all(cx),
            Cmd::Refresh => {
                cx.pics.clear();
                cx.asked.clear();
                self.after(T_LIST, 1);
            }
            Cmd::NewFolder => {
                if let Some(k) = desk::new_folder() {
                    let name = k.rsplit('\\').next().unwrap_or("").to_string();
                    let mut l = d.ents();
                    l.push(desk::Ent { key: k.clone(), name });
                    d.sync(cx, l);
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
                    Flag::Title => &mut cx.cfg.title_on,
                    Flag::Tabs => &mut cx.cfg.tabs_on,
                    Flag::Labels => &mut cx.cfg.labels,
                    Flag::Lock => &mut cx.cfg.locked,
                };
                *v = !*v;
                d.settle(cx);
                cx.dirty = true;
                self.live[2] = true;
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
        let dt = dt * self.cx.cfg.speed.clamp(0.2, 4.0);
        let cx = &mut self.cx;
        let was = std::mem::take(&mut self.live);
        if was[0] {
            self.live[0] = self.dock.frame(cx, dt);
            TYPING.set(self.dock.typing());
        }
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
        let on = self.live.iter().any(|l| *l);
        self.last = on.then_some(now);
        on
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |s: &str| args.iter().any(|a| a == s);
    if let Some(i) = args.iter().position(|a| a == "--kill") {
        let pids = args.get(i + 1).map_or(vec![], |l| l.split(',').filter_map(|p| p.parse().ok()).collect());
        return procs::kill(pids, false);
    }
    unsafe {
        let m = CreateMutexW(None, false, if quiet() { w!("Local\\NookTest") } else { w!("Local\\NookOne") }).unwrap_or_default();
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
            if let Ok(h) = FindWindowW(if quiet() { w!("NookTest") } else { w!("NookWindow") }, w!("NookMain")) {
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
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 999.0 };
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
    let first = !cfg::dir().join("config.json").exists();
    let cfg = Cfg::load();
    if first {
        desk::autostart(cfg.auto);
    }
    let main = window(MAIN, WS_POPUP, WS_EX_TOOLWINDOW, 0, 0, 0, 0, None)?;
    MAIN_H.store(main.0 as isize, Relaxed);
    let (tx, rx) = channel();
    let jobs = desk::worker(tx.clone());
    let _ = jobs.send(Job::List);
    let g = Rc::new(Gfx::new()?);
    let wall = desk::wall(&g).map_err(|e| log(&format!("wallpaper: {e}"))).ok();
    let cx = Cx { cfg, g, wall, pics: HashMap::new(), asked: HashSet::new(), jobs, out: vec![], menu: None, dirty: false };
    let dock = Dock::new(&cx)?;
    drag::accept(dock.surf.h);
    let auto = cx.cfg.auto;
    let app = App { cx, main, dock, menu: None, sets: None, tasks: None, tx, rx, live: [false; 4], last: None, begun: false, listed: false, hidden: false, auto };
    if !quiet() {
        app.tray(NIM_ADD);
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
}
