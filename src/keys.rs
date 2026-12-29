// typing while the mouse is over a dock searches in it. The dock never takes the focus from the app in front, so the keys
// are caught on their way there; only while the mouse is inside. Shortcuts that Windows keeps to itself are caught here too
use crate::{post_to, WM_COMBO, WM_TYPE};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// the dock the mouse is in
static DOCK: AtomicIsize = AtomicIsize::new(0);
static FIND: AtomicBool = AtomicBool::new(false);
// something in the dock is being renamed, that works the normal way
static EDIT: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicU64 = AtomicU64::new(0);
static OTHER: AtomicU64 = AtomicU64::new(0);
static THREAD: AtomicU32 = AtomicU32::new(0);
static BORN: AtomicBool = AtomicBool::new(false);
// the menu that's open; any click beside it closes it, whether or not Windows moves the focus
static MENU: AtomicIsize = AtomicIsize::new(0);

// the shortcut to look for, held keys << 16 | key, as RegisterHotKey has them; the Windows key on its own is 0x5b
static WANT: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
// the Windows key is down and nothing else was pressed since
static ALONE: AtomicBool = AtomicBool::new(false);
// the window that asks for a new shortcut gets every key, and what's held meanwhile
static REC: AtomicIsize = AtomicIsize::new(0);
static MODS: AtomicU32 = AtomicU32::new(0);
// keys nobody else saw go down, so nobody sees them come up either
static EATEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static AGAIN: AtomicBool = AtomicBool::new(false);
// on keys that come from here
const MARK: usize = 0x44444b;

// true when it's another one than before
pub fn want(v: u32) -> bool {
    let new = !crate::quiet() && WANT.swap(v, Relaxed) != v;
    if new {
        nudge();
    }
    new
}
pub fn record(h: Option<HWND>) {
    let h = h.map_or(0, |h| h.0 as isize);
    if !crate::quiet() && REC.load(Relaxed) != h {
        MODS.store(0, Relaxed);
        ALONE.store(false, Relaxed);
        REC.store(h, Relaxed);
        nudge();
    }
}

pub fn menu(h: Option<HWND>) {
    if !crate::quiet() {
        MENU.store(h.map_or(0, |h| h.0 as isize), Relaxed);
        nudge();
    }
}

pub fn over(h: HWND) {
    if crate::quiet() {
        return;
    }
    MOVED.store(unsafe { GetTickCount64() }, Relaxed);
    if DOCK.swap(h.0 as isize, Relaxed) == 0 {
        nudge();
    }
}
pub fn left() {
    if DOCK.swap(0, Relaxed) != 0 {
        nudge();
    }
}
pub fn state(find: bool, edit: bool) {
    FIND.store(find, Relaxed);
    EDIT.store(edit, Relaxed);
}

// a thread of its own, so a frame that's being drawn never holds up the keyboard
fn nudge() {
    let t = THREAD.load(Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_APP, WPARAM(0), LPARAM(0));
        }
        return;
    }
    // it looks at everything once it's up
    if BORN.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(|| unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let (mut hook, mut clicks): (Option<HHOOK>, Option<HHOOK>) = (None, None);
        // Windows silently drops a hook that was slow once, so one that's there for good is renewed now and then
        SetTimer(None, 0, 600_000, None);
        loop {
            if m.message == WM_TIMER {
                if let Some(h) = hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            let on = DOCK.load(Relaxed) != 0 || WANT.load(Relaxed) != 0 || REC.load(Relaxed) != 0;
            if on && hook.is_none() {
                hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), None, 0).ok();
            } else if let Some(h) = hook.take_if(|_| !on) {
                let _ = UnhookWindowsHookEx(h);
            }
            let on = MENU.load(Relaxed) != 0;
            if on && clicks.is_none() {
                clicks = SetWindowsHookExW(WH_MOUSE_LL, Some(click), None, 0).ok();
            } else if let Some(h) = clicks.take_if(|_| !on) {
                let _ = UnhookWindowsHookEx(h);
            }
            if GetMessageW(&mut m, None, 0, 0).0 <= 0 {
                break;
            }
        }
    });
}

unsafe extern "system" fn click(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let m = MENU.load(Relaxed);
    if code >= 0 && m != 0 && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
        let at = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
        if WindowFromPoint(at).0 as isize != m {
            post_to(HWND(m as _), WM_CLOSE, 0);
        }
    }
    CallNextHookEx(None, code, w, l)
}

unsafe extern "system" fn key(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    let k = &*(l.0 as *const KBDLLHOOKSTRUCT);
    if code < 0 || k.dwExtraInfo == MARK {
        return CallNextHookEx(None, code, w, l);
    }
    let vk = k.vkCode;
    let down = matches!(w.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
    let (row, bit) = (&EATEN[(vk >> 6 & 3) as usize], 1u64 << (vk & 63));
    let was = !down && row.fetch_and(!bit, Relaxed) & bit != 0;
    let rec = REC.load(Relaxed);
    if rec != 0 && (down || was) && GetForegroundWindow().0 as isize == rec {
        note(HWND(rec as _), vk, down);
        if down {
            row.fetch_or(bit, Relaxed);
        }
        return LRESULT(1);
    }
    if was {
        HELD.store(false, Relaxed);
        if is_win(vk) && ALONE.swap(false, Relaxed) {
            crate::post(WM_HOTKEY, 1, 0);
        }
        return LRESULT(1);
    }
    if rec == 0 && wanted(vk, down) {
        // one that was sent on again comes up the normal way
        if !AGAIN.swap(false, Relaxed) {
            row.fetch_or(bit, Relaxed);
        }
        return LRESULT(1);
    }
    let d = DOCK.load(Relaxed);
    if w.0 as u32 == WM_KEYDOWN && d != 0 && !EDIT.load(Relaxed) && take(HWND(d as _), k) {
        return LRESULT(1);
    }
    CallNextHookEx(None, code, w, l)
}

fn is_win(vk: u32) -> bool {
    matches!(vk, 0x5b | 0x5c)
}

// a key that does nothing, so letting go of the Windows key doesn't open Start
unsafe fn blank() {
    SendInput(&[press(0xe8, KEYBD_EVENT_FLAGS(0)), press(0xe8, KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
}

// a key for the window that asks for a shortcut
unsafe fn note(h: HWND, vk: u32, down: bool) {
    let m = match vk {
        0x12 | 0xa4 | 0xa5 => MOD_ALT.0,
        0x11 | 0xa2 | 0xa3 => MOD_CONTROL.0,
        0x10 | 0xa0 | 0xa1 => MOD_SHIFT.0,
        0x5b | 0x5c => MOD_WIN.0,
        _ => 0,
    };
    if m == 0 {
        if down {
            ALONE.store(false, Relaxed);
            post_to(h, WM_COMBO, (MODS.load(Relaxed) << 16 | vk) as usize);
        }
    } else if down {
        let all = MODS.fetch_or(m, Relaxed) | m;
        ALONE.store(all == MOD_WIN.0, Relaxed);
    } else {
        MODS.fetch_and(!m, Relaxed);
        if is_win(vk) && ALONE.swap(false, Relaxed) {
            post_to(h, WM_COMBO, 0x5b);
        }
    }
}

fn press(vk: u32, f: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk as u16), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } }
}

// the Windows key as the shortcut: it's held back until it's clear that it's pressed on its own. With another key both go on
// to whoever wants them, like for Win + E
unsafe fn alone(vk: u32, free: bool) -> bool {
    if is_win(vk) {
        // held down it comes again and again
        let had = EATEN[1].load(Relaxed) & 1 << (vk & 63) != 0;
        if !had && free {
            ALONE.store(true, Relaxed);
        }
        return had || free;
    }
    let Some(win) = [0x5b, 0x5c].into_iter().find(|k| EATEN[1].load(Relaxed) & 1 << (k & 63) != 0) else {
        return false;
    };
    ALONE.store(false, Relaxed);
    EATEN[1].fetch_and(!(1 << (win & 63)), Relaxed);
    if vk == 0x4c {
        // Windows doesn't lock for keys that aren't typed by hand
        let _ = LockWorkStation();
        return true;
    }
    SendInput(&[press(win, KEYEVENTF_EXTENDEDKEY)], std::mem::size_of::<INPUT>() as i32);
    let far = matches!(vk, 0x21..=0x28 | 0x2c..=0x2e);
    SendInput(&[press(vk, if far { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) })], std::mem::size_of::<INPUT>() as i32);
    AGAIN.store(true, Relaxed);
    true
}

// is it the shortcut; true when nobody else should get this key
unsafe fn wanted(vk: u32, down: bool) -> bool {
    let w = WANT.load(Relaxed);
    if w == 0 {
        return false;
    }
    let on = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
    let mods = [(MOD_ALT, on(VK_MENU)), (MOD_CONTROL, on(VK_CONTROL)), (MOD_SHIFT, on(VK_SHIFT)), (MOD_WIN, on(VK_LWIN) || on(VK_RWIN))];
    let mods: u32 = mods.iter().filter(|m| m.1).map(|m| m.0 .0).sum();
    if w == 0x5b {
        return down && alone(vk, mods == 0);
    }
    if vk != w & 0xffff || !down || mods != w >> 16 {
        return false;
    }
    if !HELD.swap(true, Relaxed) {
        crate::post(WM_HOTKEY, 1, 0);
        if mods & (MOD_WIN.0 | MOD_ALT.0) != 0 {
            blank();
        }
    }
    true
}

unsafe fn take(d: HWND, k: &KBDLLHOOKSTRUCT) -> bool {
    let vk = k.vkCode;
    // shift, ctrl, alt, caps lock and the Windows keys
    if matches!(vk, 0x10..=0x14 | 0x5b | 0x5c | 0xa0..=0xa5) {
        return false;
    }
    let held = |v: VIRTUAL_KEY| GetAsyncKeyState(v.0 as i32) < 0;
    let find = FIND.load(Relaxed);
    if held(VK_LWIN) || held(VK_RWIN) || held(VK_MENU) && !held(VK_CONTROL) {
        return false;
    }
    let ctrl = held(VK_CONTROL) && !held(VK_MENU);
    if find && (matches!(vk, 0x08 | 0x09 | 0x0d | 0x1b | 0x23..=0x28 | 0x2e) || ctrl && matches!(vk, 0x41 | 0x43 | 0x56 | 0x58)) {
        post_to(d, WM_KEYDOWN, vk as usize);
        return true;
    }
    if ctrl {
        return false;
    }
    let now = GetTickCount64();
    let front = GetForegroundWindow();
    if !find {
        // someone who types in another app with the mouse resting here goes on typing there
        let (moved, other) = (MOVED.load(Relaxed), OTHER.load(Relaxed));
        let mut b = [0u16; 32];
        let n = GetClassNameW(front, &mut b) as usize;
        let desk = matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW");
        if !desk && (moved <= other || now - moved > 10_000) {
            OTHER.store(now, Relaxed);
            return false;
        }
    }
    let mut keys = [0u8; 256];
    for v in [VK_SHIFT, VK_CONTROL, VK_MENU] {
        keys[v.0 as usize] = if held(v) { 0x80 } else { 0 };
    }
    keys[VK_CAPITAL.0 as usize] = (GetKeyState(VK_CAPITAL.0 as i32) & 1) as u8;
    let mut out = [0u16; 8];
    // 4: leaves a waiting accent alone
    let n = ToUnicodeEx(vk, k.scanCode, &keys, &mut out, 4, Some(GetKeyboardLayout(GetWindowThreadProcessId(front, None))));
    let c = char::decode_utf16(out[..n.max(0) as usize].iter().copied()).next().and_then(|c| c.ok());
    match c {
        Some(c) if c.is_alphanumeric() || find && !c.is_control() => {
            FIND.store(true, Relaxed);
            post_to(d, WM_TYPE, c as usize);
            true
        }
        _ => {
            OTHER.store(now, Relaxed);
            false
        }
    }
}
