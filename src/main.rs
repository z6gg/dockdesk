#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod anim;
mod cfg;
mod desk;
mod dock;
mod drag;
mod fall;
mod gfx;
mod items;
mod keys;
mod menu;
mod morph;
mod news;
mod out;
mod paper;
mod pick;
mod procs;
mod settings;
mod tasks;
mod ui;
mod update;
mod win;

use cfg::Cfg;
use desk::{Ent, Job, Msg};
use dock::{Dock, What};
use gfx::{Back, Gfx};
use menu::{Entry, Menu};
use news::News;
use out::Out;
use pick::Pick;
use serde_json::Value;
use settings::Settings;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use tasks::Tasks;
use update::{St, Up};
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
pub const PICK: isize = 7;
pub const NEWS: isize = 8;
// what the task manager's last moments play in
pub const OUT: isize = 9;
const BAND: isize = 10;

const WM_TRAY: u32 = WM_APP + 1;
const WM_WAKE: u32 = WM_APP + 2;
pub const WM_LIST: u32 = WM_APP + 3;
const WM_ASK: u32 = WM_APP + 4;
pub const WM_DROP: u32 = WM_APP + 5;
const WM_WALLP: u32 = WM_APP + 6;
pub const WM_VEIL: u32 = WM_APP + 7;
pub const WM_TYPE: u32 = WM_APP + 8;
pub const WM_COMBO: u32 = WM_APP + 9;
// a click somewhere, while a minidock is open
pub const WM_AWAY: u32 = WM_APP + 10;
// the left button went down on the empty desktop, there
pub const WM_BAND: u32 = WM_APP + 11;
// a key for the selected docks: they aren't any more (0), or they go (1)
pub const WM_PICKS: u32 = WM_APP + 12;

const T_START: usize = 1;
const T_WALL: usize = 2;
const T_QUIT: usize = 3;
const T_SAVE: usize = 4;
const T_LIST: usize = 5;
const T_MODAL: usize = 6;
const T_WATCH: usize = 7;
const T_CHECK: usize = 8;
const T_NEWS: usize = 9;
const T_CHANGES: usize = 10;

const HOUR: u32 = 3_600_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Flag {
    Title,
    Tabs,
    TabsHide,
    Labels,
    Outline,
    Fit,
    Lock,
    Desk,
    Mini,
    MiniHover,
    Grid,
    NameRow,
    NameLow,
    Tips,
    Single,
    Shake,
    MiniClick,
    ExtOpen,
    MiniMatch,
    Sizing,
    SizeSnap,
    Side,
    SideOne,
    EdgeSnap,
    Roam,
    LineOwn,
    Accent,
    Plain,
    PlainTasks,
    Intro,
    Auto,
    Updates,
    SysTasks,
}

// a setting with a few names to choose from
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    NameBack,
    MiniGrid,
    Intro,
    Tasks,
    Accent,
}

impl Choice {
    fn of(self, c: &mut Cfg) -> &mut usize {
        match self {
            Choice::NameBack => &mut c.name_back,
            Choice::MiniGrid => &mut c.d.mini_grid,
            Choice::Intro => &mut c.kind,
            Choice::Tasks => &mut c.tasks_mode,
            Choice::Accent => &mut c.acc_from,
        }
    }
    fn get(self, c: &Cfg) -> usize {
        match self {
            Choice::NameBack => c.name_back,
            Choice::MiniGrid => c.d.mini_grid,
            Choice::Intro => c.kind,
            Choice::Tasks => c.tasks_mode,
            Choice::Accent => c.acc_from,
        }
    }
}

impl Flag {
    fn get(self, c: &Cfg) -> bool {
        match self {
            Flag::Title => c.d.title_on,
            Flag::Tabs => c.d.tabs_on,
            Flag::TabsHide => c.d.tabs_hide,
            Flag::Fit => c.d.fit,
            Flag::Mini => c.d.mini,
            Flag::Outline => c.line(),
            Flag::Labels => c.labels(),
            Flag::Lock => c.locked(),
            Flag::MiniHover => c.hover(),
            Flag::Desk => c.desk,
            Flag::Grid => c.grid_on,
            Flag::NameRow => c.name_row,
            Flag::NameLow => c.name_low,
            Flag::Tips => c.tips,
            Flag::Single => c.single,
            Flag::Shake => c.shake,
            Flag::MiniClick => c.mini_click,
            Flag::ExtOpen => c.ext_open,
            Flag::MiniMatch => c.mini_match,
            Flag::Sizing => c.sizing,
            Flag::SizeSnap => c.size_snap,
            Flag::Side => c.side,
            Flag::SideOne => c.side_one,
            Flag::EdgeSnap => c.edge_snap,
            Flag::Roam => c.look().roam,
            Flag::LineOwn => c.look().line_own,
            Flag::Accent => c.acc_on,
            Flag::Plain => c.plain,
            Flag::PlainTasks => c.plain_tasks,
            Flag::Intro => c.intro,
            Flag::Auto => c.auto,
            Flag::Updates => c.updates,
            Flag::SysTasks => !c.own_tasks,
        }
    }
    // only for this dock, but for the mode
    fn set(self, c: &mut Cfg, on: bool) {
        match self {
            Flag::Title => c.d.title_on = on,
            Flag::Tabs => c.d.tabs_on = on,
            Flag::TabsHide => c.d.tabs_hide = on,
            Flag::Fit => c.d.fit = on,
            Flag::Mini => c.d.mini = on,
            Flag::Outline => c.d.line = Some(on),
            Flag::Labels => c.d.labels = Some(on),
            Flag::Lock => c.d.locked = Some(on),
            Flag::MiniHover => c.d.hover = Some(on),
            Flag::Desk => c.desk = on,
            Flag::Grid => c.grid_on = on,
            Flag::NameRow => c.name_row = on,
            Flag::NameLow => c.name_low = on,
            Flag::Tips => c.tips = on,
            Flag::Single => c.single = on,
            Flag::Shake => c.shake = on,
            Flag::MiniClick => c.mini_click = on,
            Flag::ExtOpen => c.ext_open = on,
            Flag::MiniMatch => c.mini_match = on,
            Flag::Sizing => c.sizing = on,
            Flag::SizeSnap => c.size_snap = on,
            Flag::Side => c.side = on,
            Flag::SideOne => c.side_one = on,
            Flag::EdgeSnap => {
                c.edge_snap = on;
                c.edges();
            }
            Flag::Roam => c.looks[c.mode].roam = on,
            Flag::LineOwn => c.looks[c.mode].line_own = on,
            Flag::Accent => c.acc_on = on,
            Flag::Plain => c.plain = on,
            Flag::PlainTasks => c.plain_tasks = on,
            Flag::Intro => c.intro = on,
            Flag::Auto => {
                c.auto = on;
                desk::autostart(on);
            }
            Flag::Updates => c.updates = on,
            Flag::SysTasks => c.own_tasks = !on,
        }
    }
}

// what can be done with all the selected icons at once
#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    Open,
    Group,
    Tab(usize),
    Dock(usize),
    Desk,
    Copy,
    Delete,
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
    // icons were let go on that dock, in screen pixels, each with the dock it's from
    Land(Vec<(String, isize)>, isize, i32, i32),
    // selected icons in other docks go where this one went
    Follow(String),
    Items(Act),
    // a selection starts in a dock, and every one of them ends
    Band,
    Unselect,
    // no icon is in a dock any more
    Home,
    // icons of the desktop, and files that will be on it in a moment
    Take(Vec<String>, isize, i32, i32),
    // no name: whatever is new there in the next few seconds
    Want(Vec<String>, isize, Option<(i32, i32)>),
    // files, folders or apps of this PC that get a shortcut in that dock
    Fetch(Vec<String>, usize),
    // into that dock, out of the one it's in
    Bring(String, usize),
    // asks which ones; folders or files
    Browse(bool, usize),
    // what's new since that version
    Changes(String),
    // from docks to that place on the desktop
    Back(Vec<(String, isize)>, i32, i32),
    Pick,
    PickDone,
    // look for a newer version, get it, tell about it: because somebody asked, or by itself
    Check,
    Update,
    News(bool),
    NewsDone,
    Web(String),
    // into a dock or out of it
    Put(String, usize, bool),
    Unfold(String),
    Ungroup(String),
    Eject(String),
    Wear(usize),
    Flag(Flag),
    Choose(Choice, usize),
    Mode(usize),
    Mini(usize),
    // how the task manager is: whole, floating or an island; and opens it from there
    TaskMode(usize),
    TaskOpen,
    TaskClose,
    // the same for all the selected docks
    Many(Flag),
    ManyMini(usize),
    DelMany,
    Undo,
    Redo,
    Open(String, bool),
    Reveal(String),
    Copy(String),
    Delete(String),
    Props(String),
    DragOut(String),
    Kill(Vec<u32>),
}

// the wallpaper, the one before it, and how far the new one is there
pub struct Walls {
    pub now: Option<Back>,
    pub was: Option<Back>,
    pub t: f32,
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
    // all there is in the Start menu, while something can be picked from it
    pub apps: Vec<Ent>,
    pub pics: HashMap<String, (ID2D1Bitmap1, u32)>,
    asked: HashSet<(String, u32)>,
    jobs: Sender<Job>,
    pub up: Up,
    pub out: Vec<Cmd>,
    pub menu: Option<Vec<Entry>>,
    // a menu is open
    pub busy: bool,
    // icons are being selected
    pub picking: bool,
    pub dirty: bool,
    // is there something to undo, and to do again
    pub can: (bool, bool),
}

impl Cx {
    pub fn undos(&self) -> Vec<Entry> {
        let l = [(self.can.0, "Undo", "\u{E7A7}", Cmd::Undo), (self.can.1, "Redo", "\u{E7A6}", Cmd::Redo)];
        l.into_iter().filter(|e| e.0).map(|(_, n, i, c)| Entry::new(n, i, c)).collect()
    }
    // for a window that needs all the rest while it's drawn; keep() brings them back
    pub fn lend(&mut self) -> Walls {
        Walls { now: self.wall.take(), was: self.wall_was.take(), t: self.wall_t }
    }
    pub fn keep(&mut self, w: Walls) {
        (self.wall, self.wall_was) = (w.now, w.was);
    }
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

// the rectangle that's drawn to select docks, or icons in them
struct Band {
    from: POINT,
    // Explorer has icons there, and draws its own
    own: bool,
    held: bool,
    surf: Option<gfx::Surf>,
    k: anim::Sp,
    a: gfx::R,
    // what was selected before, with Shift held it stays that way
    had: Vec<isize>,
    // it's for icons: those that were selected before in each dock
    kept: Option<Vec<HashSet<String>>>,
}

// the lines a dock keeps to while it's moved
struct Grid {
    surf: gfx::Surf,
    k: anim::Sp,
    at: RECT,
    // the two through the middle that it's on, and is that drawn
    on: Option<[bool; 2]>,
}

// the settings as they were, and as they are
#[derive(Default)]
struct Past {
    now: Value,
    back: Vec<Value>,
    next: Vec<Value>,
    // until then nothing that changes is something the user did
    hush: Option<Instant>,
}

struct App {
    cx: Cx,
    band: Option<Band>,
    grid: Option<Grid>,
    past: Past,
    main: HWND,
    docks: Vec<Dock>,
    // the one that was used last, and the one the menu is about
    cur: usize,
    asked: usize,
    veil: Option<Veil>,
    sig: String,
    icons: [HICON; 2],
    last_dt: f32,
    menu: Option<Menu>,
    sets: Option<Settings>,
    // closed, but there until the popup that was in it is out, for that many frames
    old: Option<(Settings, u8)>,
    tasks: Option<Tasks>,
    out: Option<Out>,
    pick: Option<Pick>,
    news: Option<News>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    live: [bool; 7],
    last: Option<Instant>,
    begun: bool,
    listed: bool,
    hidden: bool,
    auto: bool,
    // the mode the docks are in, to notice when it's changed
    desk: bool,
    // names of files dropped on a dock, that dock, where, and when
    wants: Vec<(String, isize, Option<(i32, i32)>, Instant)>,
    quit: bool,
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
    // for tests, instead of the real button
    static PRESSED: Cell<bool> = const { Cell::new(false) };
    static TYPING: Cell<bool> = const { Cell::new(false) };
    // the task manager can't be resized now
    pub static FIXED: Cell<bool> = const { Cell::new(false) };
    // the task manager is small, and that small it can get
    pub static TINY: Cell<Option<(f32, f32)>> = const { Cell::new(None) };
    // set while the dock itself hides its window
    pub static LEAVING: Cell<bool> = const { Cell::new(false) };
    // things with a message loop of their own, run when nothing is borrowed
    static LATER: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(vec![]) };
}
static MAIN_H: AtomicIsize = AtomicIsize::new(0);
// icons that are on their way back to the desktop; quitting waits for them
static TUCKING: AtomicBool = AtomicBool::new(false);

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
pub fn post_to(h: HWND, m: u32, w: usize) {
    unsafe {
        let _ = PostMessageW(Some(h), m, WPARAM(w), LPARAM(0));
    }
}
// for tests: with DOCKDESK_DIR set everything stays off the screen, beside one that's in use, with settings of its own
pub fn quiet() -> bool {
    static Q: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *Q.get_or_init(|| std::env::var("DOCKDESK_DIR").is_ok())
}
// for filming on a slow PC: everything takes that many times longer, and the film is sped up again
pub fn slow() -> f32 {
    static S: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("DOCKDESK_SLOW").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0f32).max(1.0))
}
const AWAY: i32 = 20000;
// frames until something new is on the screen for sure, and what was there before can go
const STAY: u8 = 4;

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
            let front = GetForegroundWindow();
            if front != h && !front.is_invalid() && !IsHungAppWindow(front).as_bool() {
                // Windows only lets the app in front hand it over, so for a moment this one belongs to it
                let (me, it) = (GetCurrentThreadId(), GetWindowThreadProcessId(front, None));
                let _ = AttachThreadInput(me, it, true);
                let _ = BringWindowToTop(h);
                let _ = SetForegroundWindow(h);
                let _ = AttachThreadInput(me, it, false);
            }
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
    let framed = k == SETS || k == TASKS || k == PICK || k == NEWS;
    let push = || Q.with(|q| q.borrow_mut().push_back(Ev { k, h: h.0 as isize, m, w: w.0, l: l.0 }));
    match m {
        WM_SETCURSOR if k != MAIN && (l.0 & 0xffff) as u32 == HTCLIENT => {
            SetCursor(LoadCursorW(None, CUR.get()).ok());
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_NCHITTEST if k == OUT || k == BAND => return LRESULT(HTTRANSPARENT as isize),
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
        WM_WINDOWPOSCHANGING if k == TASKS && !quiet() => {
            if !LEAVING.get() {
                (*(l.0 as *mut WINDOWPOS)).flags.0 &= !SWP_HIDEWINDOW.0;
            }
        }
        WM_SHOWWINDOW if (k == DOCK || k == TASKS) && w.0 == 0 && l.0 != 0 && !LEAVING.get() => return LRESULT(0),
        WM_WINDOWPOSCHANGED if (k == DOCK || k == TASKS) && !LEAVING.get() && (*(l.0 as *const WINDOWPOS)).flags.0 & SWP_HIDEWINDOW.0 != 0 => {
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
            if !IsZoomed(h).as_bool() && k != NEWS && !(k == TASKS && FIXED.get()) {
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
            // the task manager is moved like a dock, by itself
            let bar = k != TASKS && y < (win::BAR * s) as i32 && x < w - (if k == NEWS { win::ONE } else { win::BTNS } * s) as i32;
            return LRESULT(if bar { HTCAPTION } else { HTCLIENT } as isize);
        }
        WM_NCACTIVATE if framed => return DefWindowProcW(h, m, w, LPARAM(-1)),
        WM_GETMINMAXINFO if framed && k != NEWS => {
            let s = GetDpiForWindow(h) as f32 / 96.0;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = {
                let (x, y) = TINY.get().filter(|_| k == TASKS).unwrap_or((440.0, 340.0));
                POINT { x: (x * s) as i32, y: (y * s) as i32 }
            };
            return LRESULT(0);
        }
        // no bigger than the screen has room for
        WM_SIZING if k == TASKS && !quiet() => {
            let r = &mut *(l.0 as *mut RECT);
            let mut q = RECT::default();
            let _ = GetWindowRect(h, &mut q);
            let m = dock::monitor((q.left + q.right) as f32 / 2.0, (q.top + q.bottom) as f32 / 2.0, true);
            *r = RECT { left: r.left.max(m.left), top: r.top.max(m.top), right: r.right.min(m.right), bottom: r.bottom.min(m.bottom) };
            return LRESULT(1);
        }
        // Windows holds the thread while a window is moved or resized: a timer keeps it drawing
        WM_ENTERSIZEMOVE => {
            SetTimer(Some(h), T_MODAL, 10, None);
            push();
        }
        WM_EXITSIZEMOVE => {
            let _ = KillTimer(Some(h), T_MODAL);
            push();
        }
        WM_TIMER if w.0 == T_MODAL => {
            pump();
            frame();
            return LRESULT(0);
        }
        WM_SIZE | WM_MOVE if framed => {
            push();
            pump();
            frame();
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            push();
            pump();
            if framed {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            }
            return LRESULT(0);
        }
        // Windows is shutting down: when this doesn't start with it, nobody would bring the icons back
        WM_ENDSESSION if k == MAIN && w.0 != 0 => APP.with(|a| {
            if let Ok(Some(a)) = a.try_borrow_mut().as_deref_mut() {
                if !a.cx.cfg.auto && !quiet() {
                    desk::tuck(&a.owned(), false, false);
                    a.cx.cfg.tucked.clear();
                }
                a.cx.cfg.save();
            }
        }),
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

    fn dress(&self) {
        let wins = [self.sets.as_ref().map(|s| s.win.surf.h), self.tasks.as_ref().map(|t| t.win.surf.h), self.pick.as_ref().map(|p| p.win.surf.h)];
        for h in wins.into_iter().flatten() {
            for (i, k) in self.icons.iter().enumerate() {
                unsafe { SendMessageW(h, WM_SETICON, Some(WPARAM(i)), Some(LPARAM(k.0 as isize))) };
            }
        }
    }

    fn check(&mut self, asked: bool) {
        if matches!(self.cx.up.st, St::Checking | St::Loading(_)) {
            return;
        }
        if asked {
            self.cx.up.st = St::Checking;
        }
        let tx = self.tx.clone();
        desk::go(move || {
            update::tidy();
            let _ = tx.send(Msg::Up(asked, update::check()));
            wake();
        });
    }

    fn hotkey(&self) {
        let c = &self.cx.cfg;
        unsafe {
            let _ = UnregisterHotKey(Some(self.main), 1);
            // the Windows key alone, and what Windows or another app has taken, is caught on its way there
            let own = c.key_vk == 0 || c.key_vk != 0x5b && RegisterHotKey(Some(self.main), 1, HOT_KEY_MODIFIERS(c.key_mod) | MOD_NOREPEAT, c.key_vk).is_ok();
            keys::want(if own { 0 } else { c.key_mod << 16 | c.key_vk });
        }
    }

    // --- undo

    fn still(&self) -> bool {
        cfg::alike(&self.cx.cfg.snap(), &self.past.now)
    }
    fn hush(&mut self, s: f32) {
        self.past.hush = Some(Instant::now() + Duration::from_secs_f32(s));
    }
    // remembers how it was before the last change
    fn note(&mut self) {
        let v = self.cx.cfg.snap();
        let p = &mut self.past;
        let quiet = p.now.is_null() || p.hush.is_some_and(|t| Instant::now() < t);
        if !quiet && !cfg::alike(&v, &p.now) {
            p.back.push(std::mem::take(&mut p.now));
            if p.back.len() > 60 {
                p.back.remove(0);
            }
            p.next.clear();
        }
        p.now = v;
        self.cx.can = (!p.back.is_empty(), !p.next.is_empty());
    }
    fn undo(&mut self, back: bool) {
        for i in 0..self.docks.len() {
            self.cx.cfg.turn(i);
            self.docks[i].finish(&mut self.cx, true);
            self.docks[i].fold();
        }
        self.note();
        let p = &mut self.past;
        let (from, to) = if back { (&mut p.back, &mut p.next) } else { (&mut p.next, &mut p.back) };
        let Some(v) = from.pop() else { return };
        let Some(c) = self.cx.cfg.unsnap(&v) else { return };
        to.push(std::mem::replace(&mut p.now, v));
        self.recall(c);
        self.hush(1.2);
        self.past.now = self.cx.cfg.snap();
        self.cx.can = (!self.past.back.is_empty(), !self.past.next.is_empty());
    }
    fn recall(&mut self, c: Cfg) {
        let cx = &mut self.cx;
        let ids: Vec<u64> = (0..cx.cfg.docks.len()).map(|i| cx.cfg.dock(i).id).collect();
        cx.cfg = c;
        let mut old: Vec<(u64, Dock)> = ids.into_iter().zip(std::mem::take(&mut self.docks)).collect();
        for i in 0..cx.cfg.docks.len() {
            cx.cfg.turn(i);
            if let Some(j) = old.iter().position(|o| o.0 == cx.cfg.d.id) {
                let mut d = old.remove(j).1;
                d.recall(cx);
                self.docks.push(d);
                continue;
            }
            match Dock::new(cx) {
                Ok(mut d) => {
                    drag::accept(d.surf.h);
                    d.sync(cx);
                    d.enter(cx, false);
                    self.docks.push(d);
                }
                Err(e) => {
                    log(&format!("dock: {e}"));
                    cx.cfg.save();
                    again("a dock couldn't come back");
                }
            }
        }
        for (_, d) in old {
            unsafe {
                let _ = windows::Win32::System::Ole::RevokeDragDrop(d.surf.h);
            }
            shut(d.surf.h);
        }
        (self.cur, self.asked) = (0, 0);
        self.cx.dirty = true;
        self.sync();
        if std::mem::replace(&mut self.desk, self.cx.cfg.desk) != self.cx.cfg.desk {
            desk::icons(self.desk || self.hidden, true);
            self.after(T_LIST, 1);
        }
        self.live = [true; 7];
    }

    // --- selecting docks

    fn picks(&self) -> Vec<usize> {
        (0..self.docks.len()).filter(|i| self.docks[*i].picked).collect()
    }
    fn unpick(&mut self) {
        for d in self.docks.iter_mut().filter(|d| d.picked) {
            (d.picked, d.on) = (false, true);
        }
    }
    fn unselect(&mut self) {
        self.docks.iter_mut().for_each(|d| d.unselect());
    }
    // each selected icon with the dock it's in
    fn chosen(&mut self) -> Vec<(usize, String)> {
        let cx = &mut self.cx;
        let mut l = vec![];
        for (i, d) in self.docks.iter().enumerate().filter(|d| d.1.any()) {
            cx.cfg.turn(i);
            l.extend(d.chosen(cx).into_iter().map(|k| (i, k)));
        }
        cx.cfg.turn(self.cur.min(self.docks.len() - 1));
        l
    }
    // the files behind them, also the ones in groups
    fn files(&self, l: &[(usize, String)]) -> Vec<String> {
        let one = |(i, k): &(usize, String)| self.cx.cfg.dock(*i).group(k).map_or(vec![k.clone()], |g| g.items.clone());
        l.iter().flat_map(one).collect()
    }
    // on the desktop it's around docks, with Ctrl or from inside a dock around icons
    fn press(&mut self, at: POINT, inside: bool) {
        if self.hidden || self.docks.iter().any(|d| !d.ready) {
            return;
        }
        let icons = inside || ui::held(VK_CONTROL.0);
        let had = if !icons && ui::held(VK_SHIFT.0) { self.picks().into_iter().map(|i| self.docks[i].surf.h.0 as isize).collect() } else { vec![] };
        if had.is_empty() {
            self.unpick();
        }
        if let Some(s) = self.band.take().and_then(|b| b.surf) {
            shut(s.h);
        }
        let kept = icons.then(|| self.docks.iter().map(|d| d.sel.clone()).collect());
        self.band = Some(Band { from: at, own: inside || quiet() || !desk::shown(), held: true, surf: None, k: anim::Sp::at(1.0), a: gfx::R::default(), had, kept });
        self.live[0] = true;
    }
    // below the windows of apps, and above the docks
    fn stretch(&self) -> Result<gfx::Surf> {
        let v = desk::screen();
        let (w, h) = (v.right - v.left, v.bottom - v.top - 1);
        let st = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
        let q = window(BAND, WS_POPUP, st, v.left, v.top, w, h, desk::progman())?;
        let s = self.cx.g.surf(q, w as u32, h as u32, false)?;
        unsafe {
            let _ = SetLayeredWindowAttributes(q, COLORREF(0), 255, LWA_ALPHA);
            let (mut at, mut over) = (GetTopWindow(None).ok(), HWND_TOP);
            while let Some(h) = at.filter(|h| !self.docks.iter().any(|d| d.surf.h == *h)) {
                over = if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 { h } else { HWND_TOP };
                at = GetWindow(h, GW_HWNDNEXT).ok();
            }
            let _ = SetWindowPos(q, Some(over), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        Ok(s)
    }
    // true while it's there
    fn banding(&mut self, dt: f32) -> bool {
        let Some(mut b) = self.band.take() else { return false };
        if b.held {
            let at = mouse();
            let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
            b.held = if quiet() { PRESSED.get() } else { ui::held(key.0) };
            let far = (at.x - b.from.x).abs().max((at.y - b.from.y).abs()) > 4;
            if b.surf.is_none() && far && b.a.w == 0.0 {
                // with an icon in hand it's no selection
                if !b.own && desk::marked() > 0 {
                    return false;
                }
                if b.own {
                    b.surf = self.stretch().map_err(|e| log(&format!("band: {e}"))).ok();
                }
            }
            if b.a.w > 0.0 || far {
                let q = RECT { left: at.x.min(b.from.x), top: at.y.min(b.from.y), right: at.x.max(b.from.x) + 1, bottom: at.y.max(b.from.y) + 1 };
                let v = desk::screen();
                b.a = gfx::r((q.left - v.left) as f32, (q.top - v.top) as f32, (q.right - q.left) as f32, (q.bottom - q.top) as f32);
                for i in 0..self.docks.len() {
                    self.cx.cfg.turn(i);
                    let d = &mut self.docks[i];
                    if let Some(l) = &b.kept {
                        if let Some(had) = l.get(i) {
                            d.lasso(&self.cx, q, had);
                        }
                        continue;
                    }
                    let on = b.had.contains(&(d.surf.h.0 as isize)) || d.touches(&self.cx, q);
                    d.on |= on != d.picked;
                    d.picked = on;
                }
            }
        } else {
            b.k.to = 0.0;
            b.k.step(dt, 26.0);
        }
        let g = self.cx.g.clone();
        if let Some(s) = &mut b.surf {
            let (a, c) = (b.a.grow(-0.5), gfx::hex(self.cx.cfg.hue(), 1.0));
            if s.begin(&g, 1.0).is_ok() {
                s.pen(&g, || {
                    g.fill(a, 4.0, gfx::alpha(c, 0.18));
                    g.stroke(a, 4.0, gfx::alpha(c, 0.9), 1.0);
                });
                s.show();
            }
            s.fade(b.k.x.clamp(0.0, 1.0));
        }
        if b.held || b.surf.is_some() && b.k.x > 0.01 {
            self.band = Some(b);
            return true;
        }
        if let Some(s) = b.surf {
            shut(s.h);
        }
        false
    }
    // the lines of the grid, behind what's being moved; true while they're there
    fn lines(&mut self, dt: f32) -> bool {
        let mut on = self.docks.iter().find(|d| d.roams()).map(|d| d.centered());
        if let Some(t) = self.tasks.as_ref().filter(|t| t.held()) {
            let mut q = RECT::default();
            let _ = unsafe { GetWindowRect(t.win.surf.h, &mut q) };
            let p = mouse();
            let a = dock::work(p.x as f32, p.y as f32);
            on = Some([(q.left + q.right - a.left - a.right).abs() < 3, (q.top + q.bottom - a.top - a.bottom).abs() < 3]);
        }
        let on = on.filter(|_| self.cx.cfg.grid_on && !self.hidden);
        if self.grid.is_none() && on.is_none() {
            return false;
        }
        let p = mouse();
        let a = dock::work(p.x as f32, p.y as f32);
        if on.is_some() && self.grid.as_ref().is_none_or(|g| g.at != a) {
            if let Some(g) = self.grid.take() {
                shut(g.surf.h);
            }
            let (w, h) = (a.right - a.left, a.bottom - a.top - 1);
            let st = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED;
            let made = window(BAND, WS_POPUP, st, a.left, a.top, w, h, desk::progman()).and_then(|q| {
                let s = self.cx.g.surf(q, w as u32, h as u32, false)?;
                s.fade(0.0);
                unsafe {
                    let _ = SetLayeredWindowAttributes(q, COLORREF(0), 255, LWA_ALPHA);
                    let _ = SetWindowPos(q, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
                }
                Ok(s)
            });
            match made {
                Ok(surf) => self.grid = Some(Grid { surf, k: anim::Sp::at(0.0), at: a, on: None }),
                Err(e) => log(&format!("grid: {e}")),
            }
        }
        let Some(b) = &mut self.grid else { return false };
        let g = self.cx.g.clone();
        if on.is_some() && b.on != on && b.surf.begin(&g, 1.0).is_ok() {
            let mid = on.unwrap_or_default();
            let (w, h) = ((a.right - a.left) as f32, (a.bottom - a.top) as f32);
            let z = dock::square(gfx::r(0.0, 0.0, w, h), self.cx.cfg.grid_n);
            let ink = if self.cx.wall.as_ref().is_some_and(|w| w.lum > 0.5) { [0.0, 0.0, 0.0, 1.0] } else { [1.0; 4] };
            let hot = gfx::hex(self.cx.cfg.hue(), 1.0);
            b.surf.pen(&g, || {
                for (long, wide, up) in [(w, h, true), (h, w, false)] {
                    let n = (long / 2.0 / z).ceil() as i32;
                    for i in (-n..=n).filter(|i| *i != 0).chain([0]) {
                        let at = (long / 2.0 + i as f32 * z).round();
                        // the ones through the middle are easier to see, and light up when it's right on them
                        let (c, t) = match (i, mid[!up as usize]) {
                            (0, true) => (gfx::alpha(hot, 0.95), 2.0),
                            (0, _) => (gfx::alpha(ink, 0.42), 1.0),
                            _ => (gfx::alpha(ink, 0.13), 1.0),
                        };
                        let o = (t / 2.0f32).floor();
                        g.fill(if up { gfx::r(at - o, 0.0, t, wide) } else { gfx::r(0.0, at - o, wide, t) }, 0.0, c);
                    }
                }
            });
            b.surf.show();
            b.on = on;
        }
        b.k.to = on.is_some() as u8 as f32;
        b.k.step(dt, 16.0);
        b.surf.fade(b.k.x.clamp(0.0, 1.0));
        if on.is_some() || b.k.x > 0.01 {
            return true;
        }
        if let Some(b) = self.grid.take() {
            shut(b.surf.h);
        }
        false
    }

    // the menu for all the selected icons
    fn bunch(&mut self) -> Vec<Entry> {
        let l = self.chosen();
        let c = &self.cx.cfg;
        let e = |n: &str, i: &'static str, a: Act| Entry::new(n, i, Cmd::Items(a));
        let (one, groups) = (l.iter().all(|k| k.0 == l[0].0), l.iter().any(|k| cfg::gid(&k.1).is_some()));
        let d = c.dock(l[0].0);
        let mut m = vec![e("Open All", "\u{E8E5}", Act::Open)];
        if one && !groups {
            m.push(e("Group", "\u{F168}", Act::Group));
        }
        if one && d.tabs_on && d.tabs.len() > 1 {
            let kids = d.tabs.iter().enumerate().map(|(i, t)| e(&t.name, "", Act::Tab(i)).tick(i == d.tab)).collect();
            m.push(Entry::new("Move To Tab", "\u{E8DE}", Cmd::Nothing).kids(kids));
        }
        if c.docks.len() > 1 {
            let kids = (0..c.docks.len()).filter(|i| !one || *i != l[0].0).map(|i| e(&c.dock(i).title, "", Act::Dock(i))).collect();
            m.push(Entry::new("Move To Dock", "\u{E8AB}", Cmd::Nothing).kids(kids));
        }
        if c.desk {
            m.push(e("Put On Desktop", "\u{E738}", Act::Desk));
        }
        m.push(e("Copy Paths", "\u{E8C8}", Act::Copy));
        // neither whole groups nor what isn't a file
        if !groups && !l.iter().any(|k| k.1.starts_with("::")) {
            m.push(e("Delete", "\u{E74D}", Act::Delete).red());
        }
        m.push(Entry::line());
        m.push(Entry::new("Clear Selection", "\u{E8E6}", Cmd::Unselect));
        m
    }
    fn act(&mut self, a: Act) {
        let l = self.chosen();
        if l.is_empty() {
            return;
        }
        let files = self.files(&l);
        match a {
            Act::Open => files.into_iter().for_each(|k| desk::open(k, false)),
            Act::Copy => {
                let l: Vec<String> = files.into_iter().filter(|k| !k.starts_with("::")).collect();
                desk::copy(&l.join("\r\n"));
            }
            Act::Delete => desk::bin(files, self.cx.cfg.desk),
            Act::Dock(to) => l.iter().for_each(|(i, k)| self.to_dock(k, *i, to, None)),
            Act::Desk => l.iter().for_each(|(i, k)| self.put(k, *i, false, None)),
            Act::Group | Act::Tab(_) => {
                let i = l[0].0;
                self.cx.cfg.turn(i);
                let (cx, d) = (&mut self.cx, &mut self.docks[i]);
                let l: Vec<String> = l.into_iter().map(|k| k.1).collect();
                match a {
                    Act::Tab(t) => l.iter().for_each(|k| d.to_tab(cx, k, t)),
                    _ => d.bunch(cx, &l),
                }
            }
        }
        self.unselect();
    }

    // the menu for all the selected docks
    fn many(&mut self) -> Vec<Entry> {
        let l = self.picks();
        let e = Entry::new;
        let c = &mut self.cx.cfg;
        let mut all = |f: Flag| l.iter().all(|i| (c.turn(*i), f.get(c)).1);
        let (lock, mini, hover) = (all(Flag::Lock), all(Flag::Mini), all(Flag::MiniHover));
        let show = [("Name", Flag::Title), ("Tabs", Flag::Tabs), ("Icon Names", Flag::Labels), ("Outline", Flag::Outline), ("Fit All Items", Flag::Fit)];
        let show: Vec<Entry> = show.into_iter().map(|(n, f)| e(n, "", Cmd::Many(f)).flip(all(f))).collect();
        let same = |i: usize| l.iter().all(|d| c.dock(*d).mini_mode == i);
        let mut m = vec![e("View", "\u{E7B3}", Cmd::Nothing).kids(show)];
        m.push(if lock { e("Unlock", "\u{E785}", Cmd::Many(Flag::Lock)) } else { e("Lock", "\u{E72E}", Cmd::Many(Flag::Lock)) });
        if mini {
            m.push(e("Normal Docks", "\u{E740}", Cmd::Many(Flag::Mini)));
            let mut k: Vec<Entry> = dock::MINIS.iter().enumerate().map(|(i, n)| e(n, "", Cmd::ManyMini(i)).one(same(i))).collect();
            k.push(Entry::line());
            k.push(e("Open On Hover", "", Cmd::Many(Flag::MiniHover)).flip(hover));
            m.push(e("Minidock Style", "\u{E80A}", Cmd::Nothing).kids(k));
        } else {
            m.push(e("Minidocks", "\u{E73F}", Cmd::Many(Flag::Mini)));
        }
        m.push(Entry::line());
        let n = m.len();
        m.extend(self.cx.undos());
        if m.len() > n {
            m.push(Entry::line());
        }
        // one has to stay for the icons
        let n = l.len().min(self.docks.len() - 1);
        if n > 0 {
            m.push(e(&if n == 1 { "Remove 1 Dock".into() } else { format!("Remove {n} Docks") }, "\u{E74D}", Cmd::DelMany).red());
        }
        m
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
        desk::icons(self.cx.cfg.desk, true);
        // the big entrance is for whenever it starts; hiding and showing it later only fades
        let anim = self.cx.cfg.intro && std::env::args().all(|a| a != "--again");
        for i in 0..self.docks.len() {
            self.cx.cfg.turn(i);
            self.docks[i].enter(&mut self.cx, anim);
        }
        self.live[0] = true;
        if self.cx.cfg.tasks_on && self.cx.cfg.own_tasks {
            self.open_tasks(false);
        }
        self.past.now = self.cx.cfg.snap();
        self.hush(1.5);
    }

    // in front, or down on the desktop where it was left
    fn open_tasks(&mut self, front: bool) {
        if self.tasks.is_none() {
            match Tasks::new(&self.cx, self.tx.clone()) {
                Ok(t) => self.tasks = Some(t),
                Err(e) => return log(&format!("tasks: {e}")),
            }
        }
        self.live[3] = true;
        self.tasks.as_mut().unwrap().frame(&mut self.cx, 0.016);
        self.dress();
        let w = &mut self.tasks.as_mut().unwrap().win;
        w.show(front);
        if !front {
            w.sink();
            self.docks.iter().for_each(|d| win::sink(d.surf.h));
        }
        self.cx.dirty |= !std::mem::replace(&mut self.cx.cfg.tasks_on, true);
    }

    // what has to stay off the desktop
    fn owned(&self) -> Vec<String> {
        let c = &self.cx.cfg;
        let mut l = c.tucked.clone();
        if c.desk {
            l.extend((0..c.docks.len()).flat_map(|i| c.dock(i).all()).cloned());
        }
        l.sort();
        l.dedup();
        l
    }

    // in desktop mode an icon is on the desktop or in docks, never both
    fn tuck(&mut self) {
        let cx = &mut self.cx;
        let c = &cx.cfg;
        if self.quit || !self.listed || !c.desk && c.tucked.is_empty() {
            return;
        }
        let there = |k: &String| c.tucked.contains(k) && (k.starts_with("::") || std::path::Path::new(k).exists());
        let mut want: Vec<String> = if c.desk { (0..c.docks.len()).flat_map(|i| c.dock(i).all()).cloned().collect() } else { vec![] };
        want.sort();
        want.dedup();
        want.retain(|k| cx.ents.iter().any(|e| e.key == *k) || there(k));
        let on: Vec<String> = want.iter().filter(|k| !c.tucked.contains(k)).cloned().collect();
        let off: Vec<String> = c.tucked.iter().filter(|k| !want.contains(k)).cloned().collect();
        if on.is_empty() && off.is_empty() {
            return;
        }
        let back = off.iter().filter_map(|k| cx.cfg.spots.remove_entry(&k.to_lowercase())).collect();
        cx.cfg.tucked = want;
        cx.cfg.save();
        if !quiet() {
            let tx = self.tx.clone();
            desk::go(move || {
                let _one = desk::ORDER.lock();
                // where they were, for when they come back
                if !on.is_empty() {
                    let on: Vec<String> = on.iter().map(|k| k.to_lowercase()).collect();
                    let _ = tx.send(Msg::Spots(desk::before().into_iter().filter(|s| on.contains(&s.0)).collect()));
                    wake();
                }
                desk::tuck(&on, true, true);
                desk::tuck(&off, false, true);
                post(WM_LIST, 0, 0);
                desk::arrange(back, 12);
            });
        }
    }

    // files that were dropped on a dock go to that one once they're on the desktop
    fn wanted(&mut self, mut fresh: Vec<String>) {
        self.wants.retain(|w| w.3.elapsed().as_secs() < if w.0.is_empty() { 15 } else { 600 });
        let file = |k: &str| k.rsplit('\\').next().unwrap_or("").to_lowercase();
        let mut rest = None;
        for w in std::mem::take(&mut self.wants) {
            let Some(i) = self.dock_of(w.1) else { continue };
            if w.0.is_empty() {
                rest = Some((i, w.2));
                self.wants.push(w);
                continue;
            }
            let name = w.0.to_lowercase();
            let stem = name.rsplit_once('.').map_or(name.as_str(), |s| s.0);
            // Windows calls the second one "name (2)"
            let k = fresh.iter().find(|k| file(k) == name).or_else(|| fresh.iter().find(|k| file(k).starts_with(stem))).cloned();
            let k = k.or_else(|| self.cx.ents.iter().find(|e| file(&e.key) == name).map(|e| e.key.clone()));
            match k {
                Some(k) => {
                    fresh.retain(|f| *f != k);
                    self.bring(&k, i, w.2);
                }
                _ => self.wants.push(w),
            }
        }
        if let Some((i, at)) = rest {
            for k in fresh {
                self.bring(&k, i, at);
            }
        }
    }

    // into that dock, out of the one it's in
    fn bring(&mut self, k: &str, i: usize, at: Option<(i32, i32)>) {
        let c = &self.cx.cfg;
        if i >= c.docks.len() || c.dock(i).has(k) {
            return;
        }
        match (0..c.docks.len()).find(|j| c.dock(*j).has(k)) {
            Some(j) => self.to_dock(k, j, i, at),
            _ => self.put(k, i, true, at),
        }
    }

    // puts each icon in the dock it belongs to, new ones in the first
    fn sync(&mut self) {
        let cx = &mut self.cx;
        cx.cfg.turn(0);
        for e in cx.ents.iter().filter(|_| !cx.cfg.desk) {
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
        self.live[4] = true;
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
        let (title_on, tabs_on, tabs_hide, fit) = (cx.cfg.d.title_on, cx.cfg.d.tabs_on, cx.cfg.d.tabs_hide, cx.cfg.d.fit);
        cx.cfg.docks.push(cfg::Dk { title: format!("Dock {}", n + 1), cols: 4.0, rows: 1.0, title_on, tabs_on, tabs_hide, fit, id: cfg::fresh(), ..Default::default() });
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
        self.live = [true; 7];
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
        // numbers of groups that are free in both
        let from = cx.cfg.d.groups.iter().chain(&d.groups).map(|g| g.id).max().unwrap_or(0);
        for g in &mut d.groups {
            let was = format!("group:{}", g.id);
            g.id += from;
            for t in &mut d.tabs {
                t.items.iter_mut().filter(|k| **k == was).for_each(|k| *k = format!("group:{}", g.id));
            }
        }
        let t = cx.cfg.d.tab;
        // what the other one has already isn't needed twice
        let d0 = cx.cfg.d.clone();
        d.lists().for_each(|l| l.retain(|k| !d0.has(k)));
        d.tidy();
        for k in d.tabs.into_iter().flat_map(|t| t.items) {
            cx.cfg.d.tabs[t].items.push(k);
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
        self.live = [true; 7];
    }

    fn to_dock(&mut self, k: &str, from: usize, to: usize, at: Option<(i32, i32)>) {
        let cx = &mut self.cx;
        if to == from || to >= self.docks.len() || from >= self.docks.len() {
            return;
        }
        cx.cfg.turn(from);
        let mut key = k.to_string();
        let g = cx.cfg.d.group(k).cloned();
        cx.cfg.d.drop(k);
        cx.cfg.d.tidy();
        cx.cfg.turn(to);
        let mut has = cx.cfg.d.has(k);
        if let Some(mut g) = g {
            g.items.retain(|k| !cx.cfg.d.has(k));
            has = g.items.is_empty();
            g.id = cx.cfg.d.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
            key = format!("group:{}", g.id);
            if !has {
                cx.cfg.d.groups.push(g);
            }
        }
        if !has {
            self.docks[to].land(cx, &key, at);
            cx.cfg.d.tidy();
        }
        cx.dirty = true;
        self.sync();
    }

    fn put(&mut self, k: &str, i: usize, on: bool, at: Option<(i32, i32)>) {
        let cx = &mut self.cx;
        if i >= self.docks.len() || on && cx.cfg.dock(i).has(k) {
            return;
        }
        cx.cfg.turn(i);
        if on {
            self.docks[i].land(cx, k, at);
        } else {
            cx.cfg.d.drop(k);
            cx.cfg.d.tidy();
        }
        cx.dirty = true;
        self.sync();
    }
    fn dock_of(&self, h: isize) -> Option<usize> {
        self.docks.iter().position(|d| d.surf.h.0 as isize == h)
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
        keys::menu(self.menu.as_ref().map(|m| m.surf.h));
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
            if e.m == WM_LBUTTONUP {
                PRESSED.set(false);
            }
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
                if e.m == WM_RBUTTONUP && self.docks[i].picked && self.picks().len() > 1 {
                    let m = self.many();
                    return self.popup(m);
                }
                if matches!(e.m, WM_LBUTTONDOWN | WM_RBUTTONUP) && self.menu.is_none() {
                    self.unpick();
                }
                if e.m == WM_RBUTTONUP && self.docks.iter().any(|d| d.any()) {
                    let cx = &mut self.cx;
                    cx.cfg.turn(i);
                    self.docks[i].mouse(cx, e.l);
                    if !self.docks[i].chose() {
                        self.unselect();
                    } else if self.chosen().len() > 1 {
                        let m = self.bunch();
                        let m = items::trim(&self.cx.cfg, 1, m);
                        return self.popup(m);
                    }
                }
                let cx = &mut self.cx;
                cx.cfg.turn(i);
                let d = &mut self.docks[i];
                d.on = true;
                self.live[1] |= self.menu.is_some();
                match e.m {
                    WM_MOUSEMOVE => d.mouse(cx, e.l),
                    // beside an open menu a click only closes that
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if self.menu.is_some() => self.menu.iter_mut().for_each(|m| m.close()),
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
                    WM_CHAR | WM_TYPE => {
                        if let Some(c) = char::from_u32(e.w as u32) {
                            d.typed(cx, c);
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
                        keys::record(None);
                        if let Some(n) = &mut self.news {
                            n.leave(cx);
                        }
                        if let Some((o, _)) = self.old.replace((s, STAY)) {
                            shut(o.win.surf.h);
                        }
                        (self.live[2], self.live[5]) = (true, true);
                    }
                } else if let Some(s) = &mut self.sets {
                    // a click is drawn before the next one is looked at
                    if s.win.ui.rel && e.m == WM_LBUTTONDOWN {
                        s.frame(cx, 0.001, self.news.as_mut());
                    }
                    s.win.event(&cx.g, e.m, e.w, e.l);
                    // it may be gone from the screen now, or back
                    self.live[5] |= self.news.is_some();
                    if e.m == WM_KILLFOCUS {
                        s.unrecord();
                    }
                    self.live[2] = true;
                }
            }
            TASKS => {
                if e.m == WM_CLOSE {
                    if let Some(mut t) = self.tasks.take() {
                        t.drop_morph();
                        t.keep(cx);
                        cx.cfg.tasks_on = false;
                        cx.dirty = true;
                        let h = t.win.surf.h;
                        if let Some(mut o) = self.out.take() {
                            o.end();
                        }
                        match Out::new(cx, t) {
                            Ok(o) => self.out = Some(o),
                            Err(e) => {
                                log(&format!("out: {e}"));
                                shut(h);
                            }
                        }
                        self.live[6] = true;
                    }
                } else if let Some(t) = &mut self.tasks {
                    if t.win.ui.rel && e.m == WM_LBUTTONDOWN {
                        t.frame(cx, 0.001);
                    }
                    t.win.event(&cx.g, e.m, e.w, e.l);
                    self.live[3] = true;
                    if e.m == WM_ENTERSIZEMOVE || e.m == WM_EXITSIZEMOVE {
                        t.sizing = e.m == WM_ENTERSIZEMOVE;
                    }
                    if e.m == WM_ACTIVATE && e.w & 0xffff == 0 && !quiet() {
                        // not for a menu or another window of ours
                        let mut pid = 0;
                        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
                        if pid != std::process::id() {
                            t.want = false;
                            // the docks stay below it, as they were
                            t.win.sink();
                            self.docks.iter().for_each(|d| win::sink(d.surf.h));
                        }
                    }
                }
            }
            NEWS => {
                if e.m == WM_CLOSE {
                    cx.out.push(Cmd::NewsDone);
                } else if let Some(n) = &mut self.news {
                    n.event(&cx.g, e.m, e.w, e.l);
                    if e.m == WM_EXITSIZEMOVE {
                        n.moved();
                    }
                    self.live[5] = true;
                }
            }
            PICK => {
                if e.m == WM_CLOSE {
                    cx.out.push(Cmd::PickDone);
                } else if let Some(p) = &mut self.pick {
                    if p.win.ui.rel && e.m == WM_LBUTTONDOWN {
                        p.frame(cx, 0.001);
                    }
                    p.win.event(&cx.g, e.m, e.w, e.l);
                    self.live[4] = true;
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
            // the same keys put them away again
            WM_HOTKEY if e.w == 2 => self.cx.out.push(Cmd::Undo),
            WM_HOTKEY if e.w == 3 => self.cx.out.push(Cmd::Redo),
            WM_HOTKEY => match self.sets.as_ref().filter(|s| unsafe { GetForegroundWindow() } == s.win.surf.h) {
                Some(s) => post_to(s.win.surf.h, WM_CLOSE, 0),
                _ => self.cx.out.push(Cmd::Settings),
            },
            WM_TRAY => match e.l as u32 {
                WM_LBUTTONUP => self.cx.out.push(Cmd::Settings),
                WM_RBUTTONUP => {
                    let n = Entry::new;
                    let hide = if self.hidden { n("Show Docks", "\u{E7B3}", Cmd::Hide) } else { n("Hide Docks", "\u{ED1A}", Cmd::Hide) };
                    let mut l = vec![
                        n("Settings", "\u{E713}", Cmd::Settings),
                        n("Task Manager", "\u{E9D9}", Cmd::Tasks),
                        n("Add Dock", "\u{E8A9}", Cmd::NewDock),
                        hide,
                        Entry::line(),
                    ];
                    let u = self.cx.undos();
                    if !u.is_empty() {
                        l.extend(u);
                        l.push(Entry::line());
                    }
                    l.push(n("Quit", "\u{E711}", Cmd::Quit));
                    if let Some(u) = &self.cx.up.new {
                        l.insert(0, n(&format!("Update To {}", u.ver), "\u{E896}", Cmd::News(true)));
                        l.insert(1, Entry::line());
                    }
                    self.popup(l);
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
                self.note();
                self.hush(3.0);
                for i in 0..self.docks.len() {
                    self.cx.cfg.turn(i);
                    self.docks[i].rescreen(&mut self.cx);
                }
                (self.live[0], self.live[3]) = (true, true);
                self.after(T_WALL, 300);
            }
            WM_SETTINGCHANGE => {
                self.after(T_WALL, 300);
                self.wallpaper();
            }
            WM_WALLP => self.wallpaper(),
            WM_BAND => {
                PRESSED.set(true);
                self.press(POINT { x: e.w as i32, y: e.l as i32 }, false);
            }
            // that key was for the menu
            WM_PICKS if self.menu.is_some() => {}
            WM_PICKS if e.w == 0 => {
                self.unpick();
                self.unselect();
            }
            WM_PICKS => self.cx.out.push(Cmd::DelMany),
            WM_AWAY => {
                let p = POINT { x: e.w as i32, y: e.l as i32 };
                // with Ctrl or Shift more are added
                if kind(p) == 0 && !ui::held(VK_CONTROL.0) && !ui::held(VK_SHIFT.0) {
                    self.unpick();
                    if desk::bare(p) && self.menu.is_none() {
                        self.unselect();
                    }
                }
                if !ours(p) {
                    for i in 0..self.docks.len() {
                        self.cx.cfg.turn(i);
                        self.docks[i].aside(&mut self.cx, p);
                    }
                }
            }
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
                                desk::icons(self.cx.cfg.desk, false);
                            }
                        }
                        self.live = [true; 7];
                    }
                    T_CHECK => {
                        self.after(T_CHECK, HOUR / 2);
                        if self.cx.cfg.updates {
                            self.check(false);
                        }
                    }
                    // not over a game or a film
                    T_NEWS | T_CHANGES
                        if !quiet() && unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s != QUNS_ACCEPTS_NOTIFICATIONS && s != QUNS_QUIET_TIME) =>
                    {
                        self.after(e.w, HOUR / 6)
                    }
                    T_NEWS => self.cx.out.push(Cmd::News(false)),
                    T_CHANGES => {
                        let was = std::mem::replace(&mut self.cx.cfg.seen, update::ver());
                        self.cx.dirty = true;
                        self.cx.out.push(Cmd::Changes(was));
                    }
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
                    T_QUIT if TUCKING.load(Relaxed) => self.after(T_QUIT, 100),
                    T_QUIT => unsafe { PostQuitMessage(0) },
                    T_SAVE => {
                        self.note();
                        self.cx.cfg.save();
                        self.live[2] = true;
                    }
                    T_LIST => {
                        let _ = self.cx.jobs.send(Job::List(self.owned()));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn got(&mut self, m: Msg) {
        match m {
            Msg::Apps(l) => {
                self.cx.apps = l;
                self.live[4] = true;
            }
            Msg::Spots(l) => {
                self.cx.cfg.spots.extend(l);
                self.after(T_SAVE, 600);
            }
            Msg::Fetch(l, h) => {
                if let Some(i) = self.dock_of(h).filter(|_| !l.is_empty()) {
                    self.cx.out.push(Cmd::Fetch(l, i));
                }
            }
            Msg::Want(l, h) => {
                self.cx.out.push(Cmd::Want(l, h, None));
                self.after(T_LIST, 60);
            }
            Msg::List(l) => {
                let fresh = l.iter().filter(|e| self.listed && !self.cx.ents.iter().any(|x| x.key == e.key)).map(|e| e.key.clone()).collect();
                for e in &l {
                    if !self.cx.ents.iter().any(|x| x.key == e.key) {
                        // the file behind a name can be another one now
                        self.cx.pics.remove(&e.key);
                    }
                }
                self.cx.ents = l;
                let still = self.still();
                self.wanted(fresh);
                self.sync();
                if still {
                    // files that came or went aren't undone here
                    self.past.now = self.cx.cfg.snap();
                }
                if !self.listed {
                    self.listed = true;
                    self.begin();
                }
                self.tuck();
            }
            Msg::Icon(k, px, w, h, b) => {
                self.cx.asked.remove(&(k.clone(), px));
                if w > 0 {
                    if let Some(p) = self.cx.g.bmp_from(w, h, &b) {
                        self.cx.pics.insert(k, (p, px));
                    }
                    self.live[0] = true;
                    self.live[3] = true;
                    self.live[4] = true;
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
                self.live = [true; 7];
            }
            Msg::Later => self.after(T_WALL, 120),
            Msg::Up(asked, l) => {
                let up = &mut self.cx.up;
                match l {
                    // it's being installed already
                    _ if matches!(up.st, St::Loading(_)) => {}
                    Ok(n) => {
                        up.st = if n.is_some() { St::Idle } else { St::Latest };
                        if !asked && n.as_ref().is_some_and(|n| n.ver != self.cx.cfg.told) {
                            self.after(T_NEWS, 10);
                        }
                        self.cx.up.new = n;
                    }
                    Err(e) if asked => up.st = St::Failed(e),
                    _ => self.after(T_CHECK, HOUR / 6),
                }
                (self.live[2], self.live[5]) = (true, true);
            }
            Msg::Load(k) => {
                self.cx.up.st = St::Loading(k);
                (self.live[2], self.live[5]) = (true, true);
            }
            Msg::Swapped(Ok(())) => {
                self.cx.cfg.save();
                again("updated");
            }
            Msg::Swapped(Err(e)) => {
                self.cx.up.st = St::Failed(e);
                (self.live[2], self.live[5]) = (true, true);
            }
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
            self.tuck();
            self.after(T_SAVE, 600);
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
                (self.live[2], self.live[5]) = (true, true);
                self.sets.as_mut().unwrap().frame(&mut self.cx, 0.016, self.news.as_mut());
                self.dress();
                self.sets.as_mut().unwrap().win.show(true);
            }
            Cmd::Tasks if !cx.cfg.own_tasks => desk::sys_tasks(),
            Cmd::Tasks => {
                if let Some(t) = &mut self.tasks {
                    t.want = true;
                }
                self.open_tasks(true)
            }
            Cmd::TaskMode(m) => {
                self.cx.cfg.tasks_mode = m;
                self.cx.dirty = true;
                self.live[3] = true;
            }
            Cmd::TaskClose => {
                if let Some(t) = &self.tasks {
                    unsafe {
                        let _ = PostMessageW(Some(t.win.surf.h), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Cmd::TaskOpen => {
                if let Some(t) = &mut self.tasks {
                    t.want = true;
                    focus(t.win.surf.h);
                }
                self.live[3] = true;
            }
            Cmd::Quit if self.quit => {}
            Cmd::Quit => {
                self.docks.iter_mut().for_each(|d| d.show(false));
                if let Some(t) = &mut self.tasks {
                    t.win.hide();
                    self.live[3] = true;
                }
                self.tray(NIM_DELETE);
                let (l, back) = (self.owned(), self.cx.cfg.spots.clone());
                self.cx.cfg.tucked.clear();
                self.cx.cfg.save();
                self.quit = true;
                if !quiet() {
                    TUCKING.store(true, Relaxed);
                    desk::go(move || {
                        let _one = desk::ORDER.lock();
                        // all of them where they were before any went into a dock or was hidden
                        let mut want = desk::before();
                        want.retain(|w| !back.contains_key(&w.0));
                        want.extend(back.into_iter().filter(|b| l.iter().any(|k| k.to_lowercase() == b.0)));
                        desk::icons_now(true, true);
                        desk::tuck(&l, false, true);
                        for _ in 0..20 {
                            if desk::shown() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        desk::arrange(want, 12);
                        TUCKING.store(false, Relaxed);
                    });
                }
                self.after(T_QUIT, 1300);
            }
            Cmd::Hide => {
                self.hidden = !self.hidden;
                self.docks.iter_mut().for_each(|d| d.show(!self.hidden));
                if let Some(t) = &mut self.tasks {
                    if self.hidden {
                        t.win.hide();
                    } else {
                        t.win.show(false);
                    }
                    self.live[3] = true;
                }
                desk::icons(self.hidden || self.cx.cfg.desk, true);
            }
            Cmd::Changed => {
                let turned = std::mem::replace(&mut self.desk, cx.cfg.desk) != cx.cfg.desk;
                if turned {
                    self.docks.iter_mut().for_each(|d| d.fold());
                    cx.cfg.flip();
                }
                for (i, d) in self.docks.iter_mut().enumerate() {
                    cx.cfg.turn(i);
                    d.settle(cx);
                }
                cx.dirty = true;
                self.live = [true; 7];
                if self.auto != self.cx.cfg.auto {
                    self.auto = self.cx.cfg.auto;
                }
                self.hotkey();
                if turned {
                    self.sync();
                    desk::icons(self.desk || self.hidden, true);
                    self.after(T_LIST, 1);
                }
            }
            Cmd::Replay => {
                if std::mem::take(&mut self.hidden) {
                    desk::icons(cx.cfg.desk, true);
                    if let Some(t) = &mut self.tasks {
                        t.win.show(false);
                        self.live[3] = true;
                    }
                }
                for (i, d) in self.docks.iter_mut().enumerate() {
                    cx.cfg.turn(i);
                    d.enter(cx, true);
                }
            }
            Cmd::Sync => self.sync(),
            Cmd::NewDock => self.new_dock(),
            Cmd::DelDock(i) => self.del_dock(i),
            Cmd::ToDock(k, i) => self.to_dock(&k, self.cur, i, None),
            Cmd::Put(k, i, on) => self.put(&k, i, on, None),
            Cmd::Take(l, h, x, y) => {
                if let Some(i) = self.dock_of(h) {
                    l.iter().for_each(|k| self.bring(k, i, Some((x, y))));
                }
            }
            Cmd::Want(l, h, at) => self.wants.extend(l.into_iter().map(|n| (n, h, at, Instant::now()))),
            Cmd::Bring(k, i) => self.bring(&k, i, None),
            Cmd::Fetch(l, i) => {
                let Some(h) = self.docks.get(i).map(|d| d.surf.h.0 as isize) else { return };
                let tx = self.tx.clone();
                desk::go(move || {
                    let l = desk::spots(&l);
                    let names = l.iter().filter_map(|s| Some(s.1.file_name()?.to_string_lossy().into_owned())).collect();
                    l.iter().for_each(|(k, to)| desk::shortcut(k, to));
                    let _ = tx.send(Msg::Want(names, h));
                    wake();
                });
            }
            Cmd::Browse(folders, i) => {
                let (Some(h), Some(own)) = (self.docks.get(i).map(|d| d.surf.h.0 as isize), self.pick.as_ref().map(|p| p.win.surf.h.0 as isize)) else { return };
                let tx = self.tx.clone();
                desk::go(move || {
                    let _ = tx.send(Msg::Fetch(desk::browse(own, folders), h));
                    wake();
                });
            }
            Cmd::Changes(was) => {
                let n = News::changes(cx, &was);
                self.news = Some(match self.news.take() {
                    Some(o) => n.after(o),
                    _ => n,
                });
                self.live[5] = true;
            }
            Cmd::Back(l, x, y) => {
                let l: Vec<(usize, String)> = l.into_iter().filter_map(|(k, h)| Some((self.dock_of(h)?, k))).collect();
                let mut files = self.files(&l);
                for k in &files {
                    self.cx.cfg.spots.remove(&k.to_lowercase());
                }
                l.iter().for_each(|(i, k)| self.put(k, *i, false, None));
                let c = &self.cx.cfg;
                files.retain(|k| !(0..c.docks.len()).any(|i| c.dock(i).has(k)));
                // several are put down in rows, from where the mouse was
                let (dx, dy) = unsafe { (GetSystemMetrics(SM_CXICONSPACING), GetSystemMetrics(SM_CYICONSPACING)) };
                let (n, a) = (files.len() as i32, dock::work(x as f32, y as f32));
                let (x, y) = if n > 1 { (x.min(a.right - dx * n.min(4)).max(a.left), y.min(a.bottom - dy * ((n + 3) / 4)).max(a.top)) } else { (x, y) };
                desk::lay(files.into_iter().zip(0..).map(|(k, i)| (k, x + i % 4 * dx, y + i / 4 * dy)).collect());
                self.unselect();
            }
            Cmd::Band => self.press(mouse(), true),
            Cmd::Unselect => self.unselect(),
            Cmd::Items(a) => self.act(a),
            Cmd::Follow(key) => {
                let mut at = key;
                for (i, k) in self.chosen().into_iter().filter(|k| k.0 != self.cur).collect::<Vec<_>>() {
                    let to = self.cur;
                    let had: HashSet<String> = self.cx.cfg.dock(to).tabs.iter().flat_map(|t| &t.items).cloned().collect();
                    self.to_dock(&k, i, to, None);
                    self.cx.cfg.turn(to);
                    let d = &mut self.cx.cfg.d;
                    // a group has another number now
                    let Some(new) = d.tabs.iter().flat_map(|t| &t.items).find(|k| !had.contains(*k)).cloned() else { continue };
                    let there = d.home(&at).unwrap_or(at);
                    d.beside(&new, &there, true);
                    at = new;
                }
                self.sync();
            }
            Cmd::Home => {
                let c = &mut cx.cfg;
                for i in 0..c.docks.len() {
                    c.turn(i);
                    if c.desk {
                        c.d.tabs.iter_mut().for_each(|t| t.items.clear());
                        c.d.groups.clear();
                    } else {
                        c.d.away = None;
                    }
                }
                cx.dirty = true;
                self.docks.iter_mut().for_each(|d| d.fold());
                self.sync();
            }
            Cmd::Pick => {
                match &mut self.pick {
                    Some(p) => p.dock = self.cur,
                    _ => match Pick::new(cx) {
                        Ok(p) => self.pick = Some(p),
                        Err(e) => return log(&format!("pick: {e}")),
                    },
                }
                self.live[4] = true;
                self.pick.as_mut().unwrap().frame(cx, 0.016);
                self.dress();
                self.pick.as_mut().unwrap().win.show(true);
            }
            Cmd::Check => {
                self.check(true);
                self.live[2] = true;
            }
            Cmd::Update => {
                let Some(n) = cx.up.new.clone().filter(|_| !matches!(cx.up.st, St::Loading(_))) else { return };
                cx.up.st = St::Loading(0.0);
                (self.live[2], self.live[5]) = (true, true);
                let tx = self.tx.clone();
                desk::go(move || {
                    let at = Cell::new(0.0);
                    let r = update::swap(&n, |k| {
                        if k - at.get() > 0.01 {
                            at.set(k);
                            let _ = tx.send(Msg::Load(k.min(1.0)));
                            wake();
                        }
                    });
                    let _ = tx.send(Msg::Swapped(r));
                    wake();
                });
            }
            Cmd::News(asked) => {
                let Some(n) = &cx.up.new else { return };
                cx.cfg.told = n.ver.clone();
                cx.dirty = true;
                self.news = Some(match self.news.take() {
                    Some(o) if !asked || o.old() || o.closing() => News::new(cx).after(o),
                    Some(o) => o,
                    _ => News::new(cx),
                });
                self.live[5] = true;
                // it's in there
                if let Some(s) = self.sets.as_mut().filter(|_| asked) {
                    s.win.show(true);
                }
            }
            Cmd::NewsDone => {
                if let Some(n) = &mut self.news {
                    n.close();
                    self.live[5] = true;
                }
            }
            Cmd::Web(u) => desk::go(move || {
                desk::run("open", &u, "");
            }),
            Cmd::PickDone => {
                if let Some(p) = self.pick.take() {
                    cx.apps.clear();
                    cx.pics.retain(|k, _| !k.starts_with(desk::APPS));
                    unsafe {
                        let _ = DestroyWindow(p.win.surf.h);
                    }
                }
            }
            Cmd::Land(l, h, x, y) => {
                let Some(i) = self.dock_of(h) else { return };
                let l: Vec<(usize, String)> = l.into_iter().filter_map(|(k, h)| Some((self.dock_of(h)?, k))).collect();
                l.iter().for_each(|(from, k)| self.to_dock(k, *from, i, Some((x, y))));
                self.unselect();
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
                    cx.dirty = true;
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
                let on = !f.get(&cx.cfg);
                f.set(&mut cx.cfg, on);
                self.run(Cmd::Changed);
            }
            Cmd::Choose(p, i) => {
                *p.of(&mut cx.cfg) = i;
                self.run(if p == Choice::Intro { Cmd::Replay } else { Cmd::Changed });
                self.cx.dirty = true;
            }
            Cmd::Many(f) => {
                let l = self.picks();
                let c = &mut self.cx.cfg;
                let on = !l.iter().all(|i| (c.turn(*i), f.get(c)).1);
                for i in l {
                    c.turn(i);
                    f.set(c, on);
                }
                self.run(Cmd::Changed);
            }
            Cmd::ManyMini(m) => {
                for i in self.picks() {
                    self.cx.cfg.turn(i);
                    self.cx.cfg.d.mini_mode = m;
                }
                self.run(Cmd::Changed);
            }
            Cmd::DelMany => {
                let mut l = self.picks();
                if l.len() == self.docks.len() {
                    l.remove(0);
                }
                l.into_iter().rev().for_each(|i| self.del_dock(i));
                self.unpick();
            }
            Cmd::Undo => self.undo(true),
            Cmd::Redo => self.undo(false),
            Cmd::Mode(m) => {
                cx.cfg.mode = m;
                cx.dirty = true;
                self.live = [true; 7];
            }
            Cmd::Mini(m) => {
                cx.cfg.d.mini_mode = m;
                self.run(Cmd::Changed);
            }
            Cmd::Open(k, admin) => desk::open(k, admin),
            Cmd::Reveal(k) => desk::reveal(k),
            Cmd::Copy(k) => desk::copy(&k),
            Cmd::Delete(k) => desk::bin(vec![k], cx.cfg.desk),
            Cmd::Props(k) => desk::props(k),
            Cmd::DragOut(k) => {
                let (h, desk, all) = (d.surf.h, cx.cfg.desk, d.has(&k));
                let mut l = if all { self.chosen() } else { vec![] };
                // the one in hand first
                l.retain(|o| o.1 != k);
                l.insert(0, (self.cur, k));
                let files = self.files(&l);
                let l = l.into_iter().map(|(i, k)| (k, self.docks[i].surf.h.0 as isize)).collect();
                LATER.with(|q| q.borrow_mut().push(Box::new(move || drag::out(h, l, files, desk))));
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
        let dt = self.last_dt * self.cx.cfg.speed.clamp(0.2, 4.0) / slow();
        let cx = &mut self.cx;
        let mut was = std::mem::take(&mut self.live);
        if cx.wall_t < 1.0 {
            cx.wall_t = (cx.wall_t + dt * 5.0).min(1.0);
            if let Some(b) = &cx.wall {
                paper::show(&cx.wall_was.as_ref().unwrap_or(b).hues, &b.hues, cx.wall_t);
            }
            self.live = [true; 7];
            was = [true; 7];
            if cx.wall_t >= 1.0 {
                cx.wall_was = None;
            }
        }
        cx.busy = self.menu.is_some() || self.band.is_some();
        let picking = self.docks.iter().any(|d| d.any());
        was[0] |= std::mem::replace(&mut cx.picking, picking) != picking;
        let (mut typing, mut seeking) = (false, false);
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
            seeking |= d.seeking();
        }
        if let Some(i) = self.docks.iter().position(|d| d.raise) {
            self.docks[i].raise = false;
            // the others go below it, in the order they're in
            self.docks.iter().enumerate().rev().filter(|d| d.0 != i).for_each(|d| win::sink(d.1.surf.h));
            self.grid.iter().for_each(|g| win::sink(g.surf.h));
        }
        TYPING.set(typing);
        keys::state(seeking, typing);
        keys::away(self.docks.iter().any(|d| d.spread()));
        let banding = self.banding(dt) | self.lines(dt);
        let mut veiled = false;
        keys::picks(picking || self.docks.iter().any(|d| d.picked));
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
                    keys::menu(None);
                    self.live[0] = true;
                }
            }
        }
        if was[5] {
            if let Some(n) = &mut self.news {
                let home = self.sets.as_ref().filter(|s| unsafe { !IsIconic(s.win.surf.h).as_bool() }).map(|s| n.home(&s.win));
                self.live[5] |= n.step(cx, dt, home);
                // it's drawn in there, or makes it darker on its way
                was[2] = true;
                if n.gone() {
                    self.news = None;
                }
            }
        }
        if was[2] {
            if let Some(s) = &mut self.sets {
                self.live[2] |= s.frame(cx, dt, self.news.as_mut());
            }
            if let Some((s, n)) = &mut self.old {
                *n -= 1;
                self.live[2] = true;
                // the popup is on top by now, and mustn't fade away with them a second time
                if let Some(p) = self.news.as_mut().filter(|p| *n == 2 && p.leaving()) {
                    s.frame(cx, dt, Some(p));
                }
                if *n == 0 {
                    shut(s.win.surf.h);
                    self.old = None;
                }
            }
        }
        if was[6] {
            if let Some(o) = &mut self.out {
                self.live[6] = true;
                if !o.frame(&cx.g, cx.wall.as_ref(), dt) {
                    o.end();
                    self.out = None;
                }
            }
        }
        if was[3] {
            if let Some(t) = &mut self.tasks {
                self.live[3] |= t.frame(cx, dt);
            }
        }
        if was[4] {
            if let Some(p) = &mut self.pick {
                self.live[4] |= p.frame(cx, dt);
            }
        }
        self.work();
        let on = veiled || banding || self.live.iter().any(|l| *l) || self.docks.iter().any(|d| d.on);
        self.last = on.then_some(now);
        on
    }
}

// which of our windows is there, 0 when it's somebody else's
fn kind(p: POINT) -> isize {
    unsafe {
        let h = WindowFromPoint(p);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            GetWindowLongPtrW(h, GWLP_USERDATA)
        } else {
            0
        }
    }
}
fn ours(p: POINT) -> bool {
    !matches!(kind(p), 0 | DOCK | VEIL | OUT | BAND)
}

// the program's own icon
fn icon(n: i32) -> HICON {
    unsafe {
        let i = GetModuleHandleW(None).and_then(|m| LoadImageW(Some(m.into()), PCWSTR(1 as _), IMAGE_ICON, n, n, LR_SHARED));
        i.map_or(HICON::default(), |i| HICON(i.0))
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
    // as administrator, for icons that belong to everyone on this PC
    if has("--tuck") || has("--untuck") {
        return desk::tuck(&args[1..], has("--tuck"), false);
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
    let first = !cfg::dir().join("config.json").exists();
    let mut cfg = Cfg::load();
    if first {
        cfg.seen = update::ver();
    }
    let updated = cfg.seen.is_empty() || update::newer(&update::ver(), &cfg.seen);
    if first || cfg.auto && desk::strayed() {
        desk::autostart(cfg.auto);
    }
    let main = window(MAIN, WS_POPUP, WS_EX_TOOLWINDOW, 0, 0, 0, 0, None)?;
    MAIN_H.store(main.0 as isize, Relaxed);
    let (tx, rx) = channel();
    let jobs = desk::worker(tx.clone());
    let mut own = cfg.tucked.clone();
    if cfg.desk {
        own.extend((0..cfg.docks.len()).flat_map(|i| cfg.dock(i).all()).cloned());
    }
    let _ = jobs.send(Job::List(own));
    let g = Rc::new(Gfx::new()?);
    let (mut sig, mut wall) = (String::new(), None);
    match desk::wall_load("") {
        Ok(w) => {
            sig = w.sig.clone();
            paper::show(&w.hues, &w.hues, 1.0);
            wall = desk::wall_make(&g, w).ok();
        }
        Err(e) => log(&format!("wallpaper: {e}")),
    }
    let mut cx = Cx {
        cfg,
        g,
        wall,
        wall_was: None,
        wall_t: 1.0,
        ents: vec![],
        apps: vec![],
        pics: HashMap::new(),
        asked: HashSet::new(),
        jobs,
        up: Up::default(),
        out: vec![],
        menu: None,
        busy: false,
        picking: false,
        dirty: false,
        can: (false, false),
    };
    let mut docks = vec![];
    for i in 0..cx.cfg.docks.len() {
        cx.cfg.turn(i);
        let d = Dock::new(&cx)?;
        drag::accept(d.surf.h);
        docks.push(d);
    }
    let (auto, desk) = (cx.cfg.auto, cx.cfg.desk);
    let app = App {
        cx,
        band: None,
        grid: None,
        past: Past::default(),
        main,
        docks,
        cur: 0,
        asked: 0,
        veil: None,
        sig,
        icons: [(SM_CXSMICON, 16), (SM_CXICON, 48)].map(|(m, least)| icon(unsafe { GetSystemMetrics(m) }.max(least))),
        last_dt: 1.0 / 60.0,
        menu: None,
        sets: None,
        old: None,
        tasks: None,
        out: None,
        pick: None,
        news: None,
        tx,
        rx,
        live: [false; 7],
        last: None,
        begun: false,
        listed: false,
        hidden: false,
        auto,
        desk,
        wants: vec![],
        quit: false,
    };
    if !quiet() {
        app.tray(NIM_ADD);
        app.hotkey();
        keys::start();
        unsafe {
            // Ctrl + Alt + Z, and with Shift
            let m = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            let _ = RegisterHotKey(Some(main), 2, m, 0x5a);
            let _ = RegisterHotKey(Some(main), 3, m | MOD_SHIFT, 0x5a);
        }
    }
    let wait = if age() < 150.0 && app.cx.cfg.intro { app.cx.cfg.delay * 1000.0 } else { 150.0 };
    app.after(T_START, wait.max(10.0) as u32);
    if updated {
        app.after(T_CHANGES, wait as u32 + 3000);
    }
    if !quiet() || std::env::var("DOCKDESK_VER").is_ok() {
        app.after(T_CHECK, wait as u32 + if quiet() { 1000 } else { 15_000 });
    }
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
            } else {
                // what other programs send goes straight into the queue, without a message to dispatch up there
                pump();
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
