// typing while the mouse is over a dock searches in it. The dock never takes the focus from the app in front, so the keys
// are caught on their way there; only while the mouse is inside. Shortcuts that Windows keeps to itself are caught here too
use crate::{post, post_to, WM_BAND, WM_COMBO, WM_PICKS, WM_TYPE};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, HWINEVENTHOOK};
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
// a minidock is open, a click beside it closes it
static AWAY: AtomicBool = AtomicBool::new(false);
// the desktop is in front, so a click there can be the start of a selection; the mouse is only listened to while it is
static FRONT: AtomicBool = AtomicBool::new(false);
// docks are selected
static PICKS: AtomicBool = AtomicBool::new(false);

// the shortcut to look for, held keys << 16 | key, as RegisterHotKey has them; the Windows key on its own is 0x5b
static WANT: AtomicU32 = AtomicU32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);
static LAST: AtomicU64 = AtomicU64::new(0);
// the Windows key is down and nothing else was pressed since
static ALONE: AtomicBool = AtomicBool::new(false);
// the window that asks for a new shortcut gets every key, and what's held meanwhile
static REC: AtomicIsize = AtomicIsize::new(0);
static MODS: AtomicU32 = AtomicU32::new(0);
// keys nobody else saw go down, so nobody sees them come up either
static EATEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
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

pub fn away(on: bool) {
    if !crate::quiet() && AWAY.swap(on, Relaxed) != on {
        nudge();
    }
}

pub fn picks(on: bool) {
    if !crate::quiet() && PICKS.swap(on, Relaxed) != on {
        nudge();
    }
}
// starts to look out for the desktop
pub fn start() {
    if !crate::quiet() {
        FRONT.store(unsafe { faced(GetForegroundWindow()) }, Relaxed);
        nudge();
    }
}

// the desktop, or one of the docks: they belong to it, and Windows can put one in front when the desktop is clicked
unsafe fn faced(h: HWND) -> bool {
    desktop(GetAncestor(h, GA_ROOTOWNER))
}
unsafe fn desktop(h: HWND) -> bool {
    let mut b = [0u16; 32];
    let n = GetClassNameW(GetAncestor(h, GA_ROOT), &mut b) as usize;
    matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW")
}
unsafe extern "system" fn look(_: HWINEVENTHOOK, e: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    let name = |h: HWND| {
        let mut b = [0u16; 32];
        let n = GetClassNameW(h, &mut b) as usize;
        String::from_utf16_lossy(&b[..n])
    };
    crate::log(&format!("event {e:x} {} fg {} key {}", name(h), name(GetForegroundWindow()), GetAsyncKeyState(1)));
}
// another window came in front
unsafe extern "system" fn front(_: HWINEVENTHOOK, _: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    let on = faced(h);
    if FRONT.swap(on, Relaxed) == on {
        return;
    }
    nudge();
    // the click that did it was over before anybody listened
    let (mut at, key) = (POINT::default(), if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON });
    if on && GetAsyncKeyState(key.0 as i32) < 0 && GetCursorPos(&mut at).is_ok() && desktop(WindowFromPoint(at)) {
        post(WM_BAND, at.x as usize, at.y as isize);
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
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(0x3, 0x9, None, Some(look), 0, 0, WINEVENT_OUTOFCONTEXT);
        SetWinEventHook(0x8005, 0x8005, None, Some(look), 0, 0, WINEVENT_OUTOFCONTEXT);
        // Windows silently drops a hook that was slow once, so one that's there for good is renewed now and then
        SetTimer(None, 0, 600_000, None);
        loop {
            if m.message == WM_TIMER {
                if let Some(h) = hook.take() {
                    let _ = UnhookWindowsHookEx(h);
                }
            }
            let on = DOCK.load(Relaxed) != 0 || WANT.load(Relaxed) != 0 || REC.load(Relaxed) != 0 || PICKS.load(Relaxed);
            if on && hook.is_none() {
                hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), None, 0).ok();
            } else if let Some(h) = hook.take_if(|_| !on) {
                let _ = UnhookWindowsHookEx(h);
            }
            let on = MENU.load(Relaxed) != 0 || AWAY.load(Relaxed) || FRONT.load(Relaxed) || PICKS.load(Relaxed);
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
    if code >= 0 && matches!(w.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN) {
        let at = (*(l.0 as *const MSLLHOOKSTRUCT)).pt;
        if AWAY.load(Relaxed) || PICKS.load(Relaxed) {
            crate::post(crate::WM_AWAY, at.x as usize, at.y as isize);
        }
        if m != 0 && WindowFromPoint(at).0 as isize != m {
            post_to(HWND(m as _), WM_CLOSE, 0);
        }
        if w.0 as u32 == WM_LBUTTONDOWN && FRONT.load(Relaxed) && desktop(WindowFromPoint(at)) {
            post(WM_BAND, at.x as usize, at.y as isize);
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
    if rec == 0 && down && PICKS.load(Relaxed) {
        if vk == VK_ESCAPE.0 as u32 {
            post(WM_PICKS, 0, 0);
        } else if vk == VK_DELETE.0 as u32 && FRONT.load(Relaxed) {
            // Explorer would delete whatever was selected last under the docks
            row.fetch_or(bit, Relaxed);
            post(WM_PICKS, 1, 0);
            return LRESULT(1);
        }
    }
    if rec != 0 && (down || was) && GetForegroundWindow().0 as isize == rec {
        note(HWND(rec as _), vk, down);
        if down {
            row.fetch_or(bit, Relaxed);
        }
        return LRESULT(1);
    }
    if was {
        HELD.store(false, Relaxed);
        return LRESULT(1);
    }
    if rec == 0 && wanted(vk, down) {
        row.fetch_or(bit, Relaxed);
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
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xe8), dwFlags: f, dwExtraInfo: MARK, ..Default::default() } } };
    SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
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

// pressed just now, not held down. That it came up can go unseen, when a window of an administrator got in front
unsafe fn fresh() -> bool {
    let now = GetTickCount64();
    let last = LAST.swap(now, Relaxed);
    !HELD.swap(true, Relaxed) || now - last > 1200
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
        if !is_win(vk) {
            if down {
                ALONE.store(false, Relaxed);
            }
        } else if !down {
            HELD.store(false, Relaxed);
            if ALONE.swap(false, Relaxed) {
                crate::post(WM_HOTKEY, 1, 0);
            }
        } else if fresh() && mods & !MOD_WIN.0 == 0 {
            // it still works together with other keys, like for Win + E
            ALONE.store(true, Relaxed);
            blank();
        }
        return false;
    }
    if vk != w & 0xffff || !down || mods != w >> 16 {
        return false;
    }
    if fresh() {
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
