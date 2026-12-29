// the desktop itself: Explorer's icons, the wallpaper, what's on it and what can be done with it
use crate::gfx::{Back, Gfx};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;
use windows::core::{w, Interface, Result, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// --- registry

pub fn reg_str(root: HKEY, key: &str, name: &str) -> Option<String> {
    let mut b = [0u16; 2048];
    let mut n = 4096u32;
    let (k, v) = (HSTRING::from(key), HSTRING::from(name));
    unsafe { RegGetValueW(root, &k, &v, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).ok().ok()? };
    Some(String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]))
}
pub fn reg_num(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let (k, nm) = (HSTRING::from(key), HSTRING::from(name));
    unsafe { RegGetValueW(root, &k, &nm, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)).ok().ok()? };
    Some(v)
}

pub fn accent() -> u32 {
    // stored as ABGR
    let c = reg_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\DWM", "AccentColor").unwrap_or(0xffd47800);
    (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255)
}

pub fn autostart(on: bool) {
    if crate::quiet() {
        return;
    }
    let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        if on {
            let v = HSTRING::from(format!("\"{}\"", exe().display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, run, w!("Nook"), REG_SZ.0, Some(v.as_ptr() as _), (v.len() as u32 + 1) * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, run, w!("Nook"));
        }
    }
}

pub fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

// --- Explorer's icons

pub fn progman() -> Option<HWND> {
    unsafe { FindWindowW(w!("Progman"), None).ok() }
}

fn list() -> Option<HWND> {
    unsafe {
        let mut v = FindWindowExW(progman(), None, w!("SHELLDLL_DefView"), None).ok();
        let mut at = None;
        // a wallpaper app moves the icons into a window of their own
        while v.is_none() {
            at = Some(FindWindowExW(None, at, w!("WorkerW"), None).ok()?);
            v = FindWindowExW(at, None, w!("SHELLDLL_DefView"), None).ok();
        }
        FindWindowExW(v, None, w!("SysListView32"), None).ok()
    }
}

// the desktop's own menu, for a click beside the dock
pub fn desk_menu(x: i32, y: i32) {
    unsafe {
        if let Some(v) = list().and_then(|l| GetParent(l).ok()) {
            let mut pid = 0;
            GetWindowThreadProcessId(v, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(v), WM_CONTEXTMENU, WPARAM(v.0 as usize), LPARAM(((y as isize) << 16) | (x as isize & 0xffff)));
        }
    }
}

fn see(h: HWND, a: f32) {
    unsafe {
        let _ = SetLayeredWindowAttributes(h, COLORREF(0), (a.clamp(0.0, 1.0) * 255.0) as u8, LWA_ALPHA);
    }
}

fn layered(h: HWND, on: bool) {
    unsafe {
        let x = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_LAYERED.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if on { x | bit } else { x & !bit });
    }
}

// fades them out or back in, on a thread of its own
pub fn icons(show: bool, slow: bool) {
    std::thread::spawn(move || icons_now(show, slow));
}

pub fn icons_now(show: bool, slow: bool) {
    if crate::quiet() {
        return;
    }
    let Some(h) = list() else { return };
    unsafe {
        let seen = IsWindowVisible(h).as_bool();
        let hidden = reg_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "HideIcons") == Some(1);
        // they stay hidden when the user turned them off in Explorer
        if seen == show || (show && hidden) {
            return;
        }
        if slow {
            layered(h, true);
            see(h, if show { 0.0 } else { 1.0 });
            if show {
                let _ = ShowWindowAsync(h, SW_SHOWNA);
            }
            let t = std::time::Instant::now();
            loop {
                let k = (t.elapsed().as_secs_f32() / 0.55).min(1.0);
                let e = k * k * (3.0 - 2.0 * k);
                see(h, if show { e } else { 1.0 - e });
                if k >= 1.0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(8));
            }
        }
        let _ = ShowWindowAsync(h, if show { SW_SHOWNA } else { SW_HIDE });
        if slow {
            std::thread::sleep(Duration::from_millis(60));
            layered(h, false);
        }
    }
}

// --- wallpaper, drawn the way Windows lays it out over all screens

pub fn screen() -> RECT {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
    }
}

struct Pic {
    w: u32,
    h: u32,
    px: Vec<u8>,
}

fn decode(p: &str, maxw: u32, maxh: u32) -> Result<Pic> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let d = f.CreateDecoderFromFilename(&HSTRING::from(p), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?;
        let fr = d.GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        fr.GetSize(&mut w, &mut h)?;
        // never bigger than what it has to cover, or an 8K picture costs 130 MB
        let k = (maxw as f32 / w as f32).max(maxh as f32 / h as f32).min(1.0);
        let (nw, nh) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
        let sc = f.CreateBitmapScaler()?;
        sc.Initialize(&fr, nw, nh, WICBitmapInterpolationModeFant)?;
        let c = f.CreateFormatConverter()?;
        c.Initialize(&sc, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None::<&IWICPalette>, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (nw * nh * 4) as usize];
        c.CopyPixels(std::ptr::null(), nw * 4, &mut px)?;
        Ok(Pic { w: nw, h: nh, px })
    }
}

fn avg(px: &[u8]) -> f32 {
    let step = (px.len() / 4 / 4000).max(1) * 4;
    let (mut t, mut n) = (0.0, 0.0);
    for p in px.chunks_exact(4).step_by(step / 4) {
        t += p[2] as f32 * 0.3 + p[1] as f32 * 0.59 + p[0] as f32 * 0.11;
        n += 255.0;
    }
    if n > 0.0 {
        t / n
    } else {
        0.2
    }
}

pub fn wall(g: &Gfx) -> Result<Back> {
    unsafe {
        let v = screen();
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let pos = dw.GetPosition().unwrap_or(DWPOS_FILL);
        let bg = dw.GetBackgroundColor().map_or(0, |c| c.0);
        let mut all = vec![];
        for i in 0..dw.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(id) = dw.GetMonitorDevicePathAt(i) else { continue };
            // screens that are known but off have no place
            let Ok(m) = dw.GetMonitorRECT(PCWSTR(id.0)) else { continue };
            if m.right <= m.left {
                continue;
            }
            let m = if pos == DWPOS_SPAN { v } else { m };
            let p = dw.GetWallpaper(PCWSTR(id.0)).map(|p| take(p)).unwrap_or_default();
            if let Ok(pic) = decode(&p, (m.right - m.left) as u32, (m.bottom - m.top) as u32) {
                all.push((m, pic));
            }
        }
        let lum = if all.is_empty() { (bg & 255) as f32 / 255.0 } else { all.iter().map(|a| avg(&a.1.px)).sum::<f32>() / all.len() as f32 };
        let mut b = g.back((v.right - v.left) as u32, (v.bottom - v.top) as u32, |g| {
            let c = |s: u32| (bg >> s & 255) as f32 / 255.0;
            g.d2.Clear(Some(&D2D1_COLOR_F { r: c(0), g: c(8), b: c(16), a: 1.0 }));
            for (m, p) in &all {
                let Some(b) = g.bmp_from(p.w, p.h, &p.px) else { continue };
                let (mw, mh) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
                let (w, h) = (p.w as f32, p.h as f32);
                let k = match pos {
                    DWPOS_FIT => (mw / w).min(mh / h),
                    DWPOS_CENTER | DWPOS_TILE => 1.0,
                    _ => (mw / w).max(mh / h),
                };
                let (w, h) = if pos == DWPOS_STRETCH { (mw, mh) } else { (w * k, h * k) };
                let (ox, oy) = ((m.left - v.left) as f32, (m.top - v.top) as f32);
                let (x, y) = if pos == DWPOS_TILE { (ox, oy) } else { (ox + (mw - w) / 2.0, oy + (mh - h) / 2.0) };
                let area = D2D_RECT_F { left: ox, top: oy, right: ox + mw, bottom: oy + mh };
                g.d2.PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
                g.d2.DrawBitmap(&b, Some(&D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                g.d2.PopAxisAlignedClip();
            }
        })?;
        b.lum = lum;
        Ok(b)
    }
}

// what's on the screen right now, for what opens above other windows
pub fn shot(g: &Gfx, x: i32, y: i32, w: i32, h: i32) -> Result<Back> {
    unsafe {
        let sd = GetDC(None);
        let md = CreateCompatibleDC(Some(sd));
        let mut bits = std::ptr::null_mut();
        let bi = dib(w, h);
        let bm = CreateDIBSection(Some(sd), &bi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let old = SelectObject(md, bm.into());
        let _ = BitBlt(md, 0, 0, w, h, Some(sd), x, y, SRCCOPY);
        let px = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
        px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        let lum = avg(px);
        let b = g.back(w as u32, h as u32, |g| {
            if let Some(b) = g.bmp_from(w as u32, h as u32, px) {
                g.d2.DrawBitmap(&b, None, 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            }
        });
        SelectObject(md, old);
        let _ = DeleteObject(bm.into());
        let _ = DeleteDC(md);
        ReleaseDC(None, sd);
        b.map(|mut b| {
            b.lum = lum;
            b
        })
    }
}

fn dib(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}

// --- what's on the desktop

#[derive(Clone, Debug, PartialEq)]
pub struct Ent {
    pub key: String,
    pub name: String,
}

pub enum Job {
    List,
    Icon(String, u32),
}

pub enum Msg {
    List(Vec<Ent>),
    Icon(String, u32, u32, u32, Vec<u8>),
    Procs(crate::procs::Snap),
}

pub fn com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
}

pub fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub fn folder(id: &GUID) -> PathBuf {
    unsafe { SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map(|p| take(p).into()).unwrap_or_default() }
}

pub fn item(key: &str) -> Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(key), None::<&IBindCtx>) }
}

fn names(key: &str) -> Option<String> {
    unsafe { item(key).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(|p| take(p)) }
}

fn scan() -> Vec<Ent> {
    use std::os::windows::fs::MetadataExt;
    let mut out = vec![];
    // this PC, the user's files, network, the bin and the control panel; only the bin shows unless asked otherwise
    let icons = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\HideDesktopIcons\\NewStartPanel";
    for (id, off) in [
        ("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", 1),
        ("{59031a47-3f72-44a7-89c5-5595fe6b30ee}", 1),
        ("{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", 1),
        ("{645FF040-5081-101B-9F08-00AA002F954E}", 0),
        ("{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", 1),
    ] {
        if reg_num(HKEY_CURRENT_USER, icons, id).unwrap_or(off) == 0 {
            let key = format!("::{id}");
            if let Some(name) = names(&key) {
                out.push(Ent { key, name });
            }
        }
    }
    let show = reg_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "Hidden") == Some(1);
    for d in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
        let Ok(rd) = std::fs::read_dir(folder(d)) else { continue };
        let mut here: Vec<Ent> = rd
            .flatten()
            .filter(|e| {
                let a = e.metadata().map_or(0, |m| m.file_attributes());
                a & 6 != 6 && (a & 2 == 0 || show)
            })
            .filter_map(|e| {
                let key = e.path().to_string_lossy().into_owned();
                let name = names(&key).or_else(|| Some(e.file_name().to_string_lossy().into_owned()))?;
                Some(Ent { key, name })
            })
            .collect();
        here.sort_by_key(|e| e.name.to_lowercase());
        out.extend(here);
    }
    out
}

fn icon(key: &str, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let f: IShellItemImageFactory = item(key).ok()?.cast().ok()?;
        let bm = f.GetImage(SIZE { cx: px as i32, cy: px as i32 }, SIIGBF_BIGGERSIZEOK).ok()?;
        let mut o = BITMAP::default();
        GetObjectW(bm.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut o as *mut _ as _));
        let (w, h) = (o.bmWidth, o.bmHeight);
        let mut out = vec![0u8; (w * h * 4).max(0) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, bm, 0, h as u32, Some(out.as_mut_ptr() as _), &mut dib(w, h), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bm.into());
        if n == 0 {
            return None;
        }
        if out.iter().skip(3).step_by(4).all(|a| *a == 0) {
            out.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        Some((w as u32, h as u32, out))
    }
}

// one thread for everything the shell can be slow at
pub fn worker(out: Sender<Msg>) -> Sender<Job> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        com();
        while let Ok(j) = rx.recv() {
            let m = match j {
                Job::List => Msg::List(scan()),
                Job::Icon(k, px) => match icon(&k, px) {
                    Some((w, h, b)) => Msg::Icon(k, px, w, h, b),
                    // asked for again when it's there, a file can still be on its way
                    _ => Msg::Icon(k, px, 0, 0, vec![]),
                },
            };
            if out.send(m).is_err() {
                return;
            }
            crate::wake();
        }
    });
    tx
}

// --- doing things with it, each on a thread of its own: a slow one must not hold up the dock

pub fn go(f: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        com();
        f()
    });
}

pub fn run(verb: &str, file: &str, args: &str) -> bool {
    let (v, f, a) = (HSTRING::from(verb), HSTRING::from(file), HSTRING::from(args));
    let d = HSTRING::from(Path::new(file).parent().filter(|_| !file.starts_with("::")).map_or(String::new(), |p| p.to_string_lossy().into_owned()));
    let p = |s: &HSTRING| if s.is_empty() { PCWSTR::null() } else { PCWSTR(s.as_ptr()) };
    unsafe {
        let mut e = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: if verb == "properties" { SEE_MASK_INVOKEIDLIST } else { 0 },
            lpVerb: p(&v),
            lpFile: p(&f),
            lpParameters: p(&a),
            lpDirectory: p(&d),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let ok = ShellExecuteExW(&mut e);
        if let Err(e) = &ok {
            crate::log(&format!("open {file}: {e}"));
        }
        ok.is_ok()
    }
}

pub fn open(key: String, admin: bool) {
    go(move || {
        let file = if key.starts_with("::") { format!("shell:{key}") } else { key };
        run(if admin { "runas" } else { "" }, &file, "");
    });
}

// a property sheet lives on the thread that opened it, so that one stays until the sheet is gone
pub fn props(key: String) {
    go(move || {
        if run("properties", &key, "") {
            let t = std::time::Instant::now();
            unsafe {
                let mut m = MSG::default();
                loop {
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        let _ = TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                    let mut any = false;
                    let _ = EnumThreadWindows(windows::Win32::System::Threading::GetCurrentThreadId(), Some(vis), LPARAM(&mut any as *mut _ as _));
                    if !any && t.elapsed().as_secs() > 3 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        }
    });
}

unsafe extern "system" fn vis(h: HWND, l: LPARAM) -> windows::core::BOOL {
    if IsWindowVisible(h).as_bool() {
        *(l.0 as *mut bool) = true;
    }
    true.into()
}

// the command that opens a folder on this PC: Explorer, or whatever took its place
pub fn folder_cmd() -> String {
    for class in ["Directory", "Folder"] {
        let verb = reg_str(HKEY_CLASSES_ROOT, &format!("{class}\\shell"), "").filter(|v| !v.is_empty() && v != "none").unwrap_or("open".into());
        let verb = verb.split(',').next().unwrap_or("open").trim().to_string();
        if let Some(c) = reg_str(HKEY_CLASSES_ROOT, &format!("{class}\\shell\\{verb}\\command"), "").filter(|c| !c.is_empty()) {
            return c;
        }
    }
    String::new()
}

fn first(cmd: &str) -> &str {
    let c = cmd.trim();
    match c.strip_prefix('"') {
        Some(r) => r.split('"').next().unwrap_or(""),
        _ => c.to_lowercase().find(".exe").map_or(c, |i| &c[..i + 4]),
    }
}

pub fn app_name(cmd: &str, none: &str) -> String {
    let e = first(cmd);
    if e.is_empty() {
        return none.into();
    }
    describe(e).unwrap_or_else(|| Path::new(e).file_stem().map_or(none.into(), |s| s.to_string_lossy().into_owned()))
}

pub fn reveal(path: String) {
    go(move || {
        let cmd = folder_cmd();
        let low = cmd.to_lowercase();
        let exe = first(&cmd).to_string();
        // Directory Opus hooks the shell's own "show in folder" and selects the file, so it goes the same way as Explorer
        if low.contains("rustyfiles") {
            run("", &exe, &format!("--select \"{path}\""));
        } else if low.is_empty() || low.contains("explorer.exe") || low.contains("dopus") {
            unsafe {
                let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
                if SHParseDisplayName(&HSTRING::from(&path), None::<&IBindCtx>, &mut id, 0, None).is_ok() {
                    let _ = SHOpenFolderAndSelectItems(id, None, 0);
                    ILFree(Some(id));
                }
            }
        } else if let Some(p) = Path::new(&path).parent() {
            run("", &p.to_string_lossy(), "");
        }
    });
}

// a program that took over taskmgr.exe (Feather, Process Explorer) is put in front of it by Windows itself
pub fn sys_tasks() {
    go(|| {
        run("", "taskmgr.exe", "");
    });
}

pub fn sys_tasks_name() -> String {
    let k = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
    app_name(&reg_str(HKEY_LOCAL_MACHINE, k, "Debugger").unwrap_or_default(), "Windows Task Manager")
}

fn op(what: u32, from: &str, to: &str) -> bool {
    let (f, t) = (format!("{from}\0\0").encode_utf16().collect::<Vec<_>>(), format!("{to}\0\0").encode_utf16().collect::<Vec<_>>());
    let mut o = SHFILEOPSTRUCTW {
        wFunc: what,
        pFrom: PCWSTR(f.as_ptr()),
        pTo: PCWSTR(t.as_ptr()),
        fFlags: (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0) as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut o) == 0 && !o.fAnyOperationsAborted.as_bool() }
}

pub fn bin(path: String) {
    go(move || {
        op(FO_DELETE, &path, "");
        crate::post(crate::WM_LIST, 0, 0);
    });
}

pub fn empty_bin() {
    go(|| unsafe {
        let _ = SHEmptyRecycleBinW(None, None, 0);
    });
}

// the new full path; the extension stays when it isn't shown
pub fn renamed(key: &str, shown: &str, name: &str) -> Option<String> {
    let name: String = name.trim().chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    if name.is_empty() || name == shown {
        return None;
    }
    let p = Path::new(key);
    let full = p.file_name()?.to_string_lossy().into_owned();
    let ext = full.strip_prefix(shown).filter(|e| e.starts_with('.')).unwrap_or("").to_string();
    Some(p.with_file_name(name + &ext).to_string_lossy().into_owned())
}

pub fn rename(from: String, to: String) {
    go(move || {
        op(FO_RENAME, &from, &to);
        crate::post(crate::WM_LIST, 0, 0);
    });
}

pub fn new_folder() -> Option<String> {
    let d = folder(&FOLDERID_Desktop);
    (1..99)
        .map(|i| d.join(if i == 1 { "New folder".into() } else { format!("New folder ({i})") }))
        .find(|p| std::fs::create_dir(p).is_ok())
        .map(|p| p.to_string_lossy().into_owned())
}

pub fn describe(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u8; n as usize];
        GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).ok()?;
        let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(b.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut at, &mut len).as_bool() || len < 4 {
            return None;
        }
        let t = *(at as *const [u16; 2]);
        let q = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\FileDescription", t[0], t[1]));
        if !VerQueryValueW(b.as_ptr() as _, &q, &mut at, &mut len).as_bool() || len < 2 {
            return None;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(at as *const u16, len as usize - 1));
        let s = s.trim_matches(['\0', ' ']).to_string();
        (!s.is_empty()).then_some(s)
    }
}

// --- clipboard

pub fn copy(t: &str) {
    let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(m) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            std::ptr::copy_nonoverlapping(u.as_ptr(), GlobalLock(m) as *mut u16, u.len());
            let _ = GlobalUnlock(m);
            let _ = SetClipboardData(13, Some(HANDLE(m.0)));
        }
        let _ = CloseClipboard();
    }
}

pub fn pasted() -> String {
    unsafe {
        if OpenClipboard(None).is_err() {
            return String::new();
        }
        let mut s = String::new();
        if let Ok(h) = GetClipboardData(13) {
            let p = GlobalLock(HGLOBAL(h.0)) as *const u16;
            if !p.is_null() {
                s = PCWSTR(p).to_string().unwrap_or_default();
                let _ = GlobalUnlock(HGLOBAL(h.0));
            }
        }
        let _ = CloseClipboard();
        s.lines().next().unwrap_or("").to_string()
    }
}
