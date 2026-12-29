// typing while the mouse is over a dock searches in it. The dock never takes the focus from the app in front, so the keys
// are caught on their way there; only while the mouse is inside
use crate::{post_to, WM_TYPE};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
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
        loop {
            let on = DOCK.load(Relaxed) != 0;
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
    let d = DOCK.load(Relaxed);
    let down = w.0 as u32 == WM_KEYDOWN;
    if code >= 0 && down && d != 0 && !EDIT.load(Relaxed) && take(HWND(d as _), &*(l.0 as *const KBDLLHOOKSTRUCT)) {
        return LRESULT(1);
    }
    CallNextHookEx(None, code, w, l)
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
