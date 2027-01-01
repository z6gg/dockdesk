// the desktop itself: Explorer's icons, the wallpaper, what's on it and what can be done with it
use crate::gfx::{Back, Gfx};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{w, Interface, Result, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

// E_PENDING: Windows is still writing the file
const LATER: windows::core::HRESULT = windows::core::HRESULT(0x8000000Au32 as i32);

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

// what starts with Windows is another copy, or this one where it was before
pub fn strayed() -> bool {
    reg_str(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "DockDesk").is_some_and(|t| t != format!("\"{}\"", exe().display()))
}
pub fn autostart(on: bool) {
    if crate::quiet() {
        return;
    }
    let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    unsafe {
        if on {
            let v = HSTRING::from(format!("\"{}\"", exe().display()));
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, run, w!("DockDesk"), REG_SZ.0, Some(v.as_ptr() as _), (v.len() as u32 + 1) * 2);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, run, w!("DockDesk"));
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

// are there icons on the desktop, and how many are selected
pub fn shown() -> bool {
    list().is_some_and(|h| unsafe { IsWindowVisible(h).as_bool() })
}
pub fn marked() -> usize {
    let mut n = 0;
    if let Some(h) = list() {
        // LVM_GETSELECTEDCOUNT
        unsafe { SendMessageTimeoutW(h, 0x1032, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 100, Some(&mut n)) };
    }
    n
}

// the desktop's own menu, for a click beside the dock
pub fn desk_menu(x: i32, y: i32) {
    if crate::quiet() {
        return;
    }
    unsafe {
        if let Some(v) = list().and_then(|l| GetParent(l).ok()) {
            let mut pid = 0;
            GetWindowThreadProcessId(v, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            let _ = PostMessageW(Some(v), WM_CONTEXTMENU, WPARAM(v.0 as usize), LPARAM(((y as isize) << 16) | (x as isize & 0xffff)));
        }
    }
}

// fades them out or back in, on a thread of its own
pub fn icons(show: bool, slow: bool) {
    go(move || icons_now(show, slow));
}

pub fn icons_now(show: bool, slow: bool) {
    if crate::quiet() {
        return;
    }
    let Some(h) = list() else { return };
    let hidden = reg_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "HideIcons") == Some(1);
    // they stay hidden when the user turned them off in Explorer
    if unsafe { IsWindowVisible(h).as_bool() } == show || (show && hidden) {
        return;
    }
    if !show {
        *HID.lock().unwrap() = Some((screen(), places()));
    }
    // Explorer's own windows are left alone, making them see-through turns the desktop black. Instead a picture
    // of the desktop covers it, the icons change under that, and the picture fades away
    match photo().filter(|_| slow) {
        Some(p) => crate::post(crate::WM_VEIL, Box::into_raw(Box::new(p)) as usize, show as isize),
        _ => toggle(show),
    }
}

pub fn toggle(show: bool) {
    if let Some(h) = list() {
        unsafe {
            let _ = ShowWindowAsync(h, if show { SW_SHOWNA } else { SW_HIDE });
        }
        // back as they were, unless the screen is another one by now
        if let Some((_, l)) = show.then(|| HID.lock().unwrap().take()).flatten().filter(|h| h.0 == screen()) {
            go(move || {
                std::thread::sleep(Duration::from_millis(150));
                arrange(l, 4);
            });
        }
    }
}

// the desktop as it is, whatever is in front of it
fn photo() -> Option<Pic> {
    unsafe {
        let v = screen();
        let (w, h) = (v.right - v.left, v.bottom - v.top);
        let sd = GetDC(None);
        let md = CreateCompatibleDC(Some(sd));
        let mut bits = std::ptr::null_mut();
        let bm = CreateDIBSection(Some(sd), &dib(w, h), DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(md, bm.into());
        let ok = PrintWindow(progman()?, md, PRINT_WINDOW_FLAGS(2)).as_bool();
        let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
        SelectObject(md, old);
        let _ = DeleteObject(bm.into());
        let _ = DeleteDC(md);
        ReleaseDC(None, sd);
        px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        (ok && avg(&px) > 0.004).then_some(Pic { w: w as u32, h: h as u32, px })
    }
}

// --- wallpaper, drawn the way Windows lays it out over all screens

pub fn screen() -> RECT {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
    }
}

pub struct Pic {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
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

// the app's own icon, that many pixels wide
pub fn logo(g: &Gfx, n: i32) -> Option<ID2D1Bitmap1> {
    unsafe {
        let me = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok()?;
        let i = HICON(LoadImageW(Some(me.into()), PCWSTR(1 as _), IMAGE_ICON, n, n, LR_DEFAULTCOLOR).ok()?.0);
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let b = f.CreateBitmapFromHICON(i);
        let _ = DestroyIcon(i);
        let c = f.CreateFormatConverter().ok()?;
        c.Initialize(&b.ok()?, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None::<&IWICPalette>, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut px = vec![0u8; (n * n * 4) as usize];
        c.CopyPixels(std::ptr::null(), n as u32 * 4, &mut px).ok()?;
        g.bmp_from(n as u32, n as u32, &px)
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

// how many spots of the wallpaper are looked at, to know how light it is
const GRID: (usize, usize) = (96, 54);

// everything it takes to draw it, read on another thread
pub struct Wall {
    pub sig: String,
    v: RECT,
    bg: u32,
    // a screen, the picture on it and where that goes
    all: Vec<(RECT, Pic, [f32; 4])>,
    lum: f32,
    pub hues: crate::paper::Hues,
}

// nothing when it's still the one from before, or not there yet
pub fn wall_load(was: &str) -> Result<Wall> {
    unsafe {
        let v = screen();
        let dw: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let pos = dw.GetPosition().unwrap_or(DWPOS_FILL);
        let bg = dw.GetBackgroundColor().map_or(0, |c| c.0);
        let mut sig = format!("{bg} {} {v:?}", pos.0);
        let mut on = vec![];
        for i in 0..dw.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(id) = dw.GetMonitorDevicePathAt(i) else {
                continue;
            };
            // screens that are known but off have no place
            let Ok(m) = dw.GetMonitorRECT(PCWSTR(id.0)) else {
                continue;
            };
            if m.right <= m.left {
                continue;
            }
            let m = if pos == DWPOS_SPAN { v } else { m };
            let p = dw.GetWallpaper(PCWSTR(id.0)).map(|p| take(p)).unwrap_or_default();
            sig += &format!("|{p} {m:?} {:?}", std::fs::metadata(&p).and_then(|m| m.modified()).ok());
            on.push((m, p));
        }
        if sig == was {
            return Err(S_FALSE.into());
        }
        let (mut all, mut lost) = (vec![], false);
        for (m, p) in on {
            match decode(&p, (m.right - m.left) as u32, (m.bottom - m.top) as u32) {
                Ok(pic) => {
                    let (mw, mh) = ((m.right - m.left) as f32, (m.bottom - m.top) as f32);
                    let (w, h) = (pic.w as f32, pic.h as f32);
                    let k = match pos {
                        DWPOS_FIT => (mw / w).min(mh / h),
                        DWPOS_CENTER | DWPOS_TILE => 1.0,
                        _ => (mw / w).max(mh / h),
                    };
                    let (w, h) = if pos == DWPOS_STRETCH { (mw, mh) } else { (w * k, h * k) };
                    let (ox, oy) = ((m.left - v.left) as f32, (m.top - v.top) as f32);
                    let (x, y) = if pos == DWPOS_TILE { (ox, oy) } else { (ox + (mw - w) / 2.0, oy + (mh - h) / 2.0) };
                    all.push((m, pic, [x, y, w, h]));
                }
                _ => lost |= !p.is_empty(),
            }
        }
        // the file is still being written
        if lost && all.is_empty() && !was.is_empty() {
            return Err(LATER.into());
        }
        let own = |s: u32| (bg >> s & 255) as f32 / 255.0;
        let flat = own(0) * 0.3 + own(8) * 0.59 + own(16) * 0.11;
        let (vw, vh) = ((v.right - v.left) as f32, (v.bottom - v.top) as f32);
        // the color at a place, from the top left of all screens
        let at = |x: f32, y: f32| {
            all.iter().find_map(|(m, p, q)| {
                let (sx, sy) = (x + v.left as f32, y + v.top as f32);
                if sx < m.left as f32 || sx >= m.right as f32 || sy < m.top as f32 || sy >= m.bottom as f32 {
                    return None;
                }
                let (u, w) = ((x - q[0]) / q[2] * p.w as f32, (y - q[1]) / q[3] * p.h as f32);
                if u < 0.0 || w < 0.0 || u >= p.w as f32 || w >= p.h as f32 {
                    return None;
                }
                let i = (w as usize * p.w as usize + u as usize) * 4;
                Some([p.px[i + 2], p.px[i + 1], p.px[i]])
            })
        };
        let mut grid = Vec::with_capacity(GRID.0 * GRID.1);
        for y in 0..GRID.1 {
            for x in 0..GRID.0 {
                let mut t = 0.0;
                for (dx, dy) in [(0.2, 0.3), (0.7, 0.2), (0.4, 0.8), (0.8, 0.7)] {
                    let (px, py) = ((x as f32 + dx) * vw / GRID.0 as f32, (y as f32 + dy) * vh / GRID.1 as f32);
                    t += at(px, py).map_or(flat, |c| (c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11) / 255.0);
                }
                grid.push(t / 4.0);
            }
        }
        let lum = grid.iter().sum::<f32>() / grid.len() as f32;
        // the main screen's, which starts at 0, 0
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32);
        let bare = [bg as u8, (bg >> 8) as u8, (bg >> 16) as u8];
        let spot = |i: usize| at(((i % 128) as f32 + 0.5) / 128.0 * sw - v.left as f32, ((i / 128) as f32 + 0.5) / 72.0 * sh - v.top as f32).unwrap_or(bare);
        let hues = crate::paper::hues(&(0..128 * 72).map(spot).collect::<Vec<_>>(), lum > 0.5);
        Ok(Wall { sig, v, bg, all, lum, hues })
    }
}

pub fn wall_make(g: &Gfx, w: Wall) -> Result<Back> {
    let v = w.v;
    let mut b = g.back((v.right - v.left) as u32, (v.bottom - v.top) as u32, |g| unsafe {
        let c = |s: u32| (w.bg >> s & 255) as f32 / 255.0;
        g.d2.Clear(Some(&D2D1_COLOR_F { r: c(0), g: c(8), b: c(16), a: 1.0 }));
        for (m, p, q) in &w.all {
            let Some(b) = g.bmp_from(p.w, p.h, &p.px) else {
                continue;
            };
            let area = D2D_RECT_F { left: (m.left - v.left) as f32, top: (m.top - v.top) as f32, right: (m.right - v.left) as f32, bottom: (m.bottom - v.top) as f32 };
            g.d2.PushAxisAlignedClip(&area, D2D1_ANTIALIAS_MODE_ALIASED);
            g.d2.DrawBitmap(&b, Some(&D2D_RECT_F { left: q[0], top: q[1], right: q[0] + q[2], bottom: q[1] + q[3] }), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            g.d2.PopAxisAlignedClip();
        }
    })?;
    (b.lum, b.hues) = (w.lum, w.hues);
    Ok(b)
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

pub fn dib(w: i32, h: i32) -> BITMAPINFO {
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
    Apps,
    List(Vec<String>),
    Icon(String, u32),
    // what the one in use was made from
    Wall(String),
}

pub enum Msg {
    Apps(Vec<Ent>),
    // where icons were on the desktop before they went into a dock
    Spots(Spots),
    // files from anywhere on this PC, for the dock with that window
    Fetch(Vec<String>, isize),
    Want(Vec<String>, isize),
    List(Vec<Ent>),
    Icon(String, u32, u32, u32, Vec<u8>),
    Wall(Box<Wall>),
    // the picture can't be read yet
    Later,
    Procs(crate::procs::Snap),
    // was it asked for, and what came of it
    Up(bool, crate::update::Res<Option<crate::update::New>>),
    Load(f32),
    Swapped(crate::update::Res<()>),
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

// "tucked" are the ones hidden because a dock has them
fn scan(tucked: &[String]) -> Vec<Ent> {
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
        let key = format!("::{id}");
        if reg_num(HKEY_CURRENT_USER, icons, id).unwrap_or(off) == 0 || tucked.contains(&key) {
            if let Some(name) = names(&key) {
                out.push(Ent { key, name });
            }
        }
    }
    let show = reg_num(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "Hidden") == Some(1);
    for d in [&FOLDERID_Desktop, &FOLDERID_PublicDesktop] {
        let Ok(rd) = std::fs::read_dir(folder(d)) else {
            continue;
        };
        let mut here: Vec<Ent> = rd
            .flatten()
            .filter(|e| {
                let a = e.metadata().map_or(0, |m| m.file_attributes());
                a & 6 != 6 && (a & 2 == 0 || show) || tucked.contains(&e.path().to_string_lossy().into_owned())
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

fn grab(f: &IShellItemImageFactory, px: u32) -> Option<Pic> {
    unsafe {
        let bm = f.GetImage(SIZE { cx: px as i32, cy: px as i32 }, SIIGBF_BIGGERSIZEOK).ok()?;
        let mut o = BITMAP::default();
        GetObjectW(bm.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut o as *mut _ as _));
        let (w, h) = (o.bmWidth, o.bmHeight);
        let mut out = vec![0u8; (w * h * 4).max(0) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, bm, 0, h as u32, Some(out.as_mut_ptr() as _), &mut dib(w, h), DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bm.into());
        if n == 0 || w <= 0 {
            return None;
        }
        if out.iter().skip(3).step_by(4).all(|a| *a == 0) {
            out.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        // colors brighter than their alpha weren't multiplied by it yet
        if out.chunks_exact(4).any(|p| p[0].max(p[1]).max(p[2]) > p[3]) {
            for p in out.chunks_exact_mut(4) {
                for i in 0..3 {
                    p[i] = (p[i] as u32 * p[3] as u32 / 255) as u8;
                }
            }
        }
        Some(Pic { w: w as u32, h: h as u32, px: out })
    }
}

// a cubic a bit sharper than Mitchell's (B 0.1, C 0.5), as wide as it has to be when making something smaller: crisp, with hardly any halo
fn shrink(p: &Pic, w: usize, h: usize) -> Vec<f32> {
    let weigh = |from: usize, to: usize| -> Vec<(usize, Vec<f32>)> {
        let k = from as f32 / to as f32;
        let wide = k.max(1.0);
        (0..to)
            .map(|i| {
                let c = (i as f32 + 0.5) * k - 0.5;
                let (lo, hi) = ((c - 2.0 * wide).ceil().max(0.0) as usize, ((c + 2.0 * wide).floor() as usize).min(from - 1));
                let mut v: Vec<f32> = (lo..=hi)
                    .map(|j| {
                        let x = ((j as f32 - c) / wide).abs();
                        if x < 1.0 {
                            (8.1 * x * x * x - 13.8 * x * x + 5.8) / 6.0
                        } else if x < 2.0 {
                            (-3.1 * x * x * x + 15.6 * x * x - 25.2 * x + 12.8) / 6.0
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let t: f32 = v.iter().sum();
                v.iter_mut().for_each(|x| *x /= t);
                (lo, v)
            })
            .collect()
    };
    let (pw, ph) = (p.w as usize, p.h as usize);
    let mut mid = vec![0f32; w * ph * 4];
    for (x, (lo, v)) in weigh(pw, w).iter().enumerate() {
        for y in 0..ph {
            for (j, k) in v.iter().enumerate() {
                let i = (y * pw + lo + j) * 4;
                for c in 0..4 {
                    mid[(y * w + x) * 4 + c] += p.px[i + c] as f32 * k;
                }
            }
        }
    }
    let mut out = vec![0f32; w * h * 4];
    for (y, (lo, v)) in weigh(ph, h).iter().enumerate() {
        for (j, k) in v.iter().enumerate() {
            for i in 0..w * 4 {
                out[y * w * 4 + i] += mid[(lo + j) * w * 4 + i] * k;
            }
        }
    }
    out
}

// exactly px big. The shell only has a few sizes and scales the rest itself, badly, so this starts from the biggest
fn icon(key: &str, px: u32) -> Option<(u32, u32, Vec<u8>)> {
    let f: IShellItemImageFactory = item(key).ok()?.cast().ok()?;
    let mut p = grab(&f, px.max(256))?;
    let (mut x0, mut y0, mut x1, mut y1) = (p.w, p.h, 0, 0);
    for (i, q) in p.px.chunks_exact(4).enumerate() {
        if q[3] > 10 {
            let (x, y) = (i as u32 % p.w, i as u32 / p.w);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    // an icon that only comes small sits in the middle of a big empty square
    if p.w > px && x1 > x0 && (x1 - x0).max(y1 - y0) < p.w * 2 / 5 {
        let (w, h) = (x1 - x0, y1 - y0);
        match grab(&f, 48).filter(|q| q.w <= 64) {
            Some(q) => p = q,
            _ => {
                let cut = (y0..y1).flat_map(|y| p.px[((y * p.w + x0) * 4) as usize..((y * p.w + x1) * 4) as usize].to_vec()).collect();
                p = Pic { w, h, px: cut };
            }
        }
    }
    let n = px as usize;
    let k = n as f32 / p.w.max(p.h) as f32;
    let (w, h) = (((p.w as f32 * k).round() as usize).clamp(1, n), ((p.h as f32 * k).round() as usize).clamp(1, n));
    let mut out = vec![0u8; n * n * 4];
    let (ox, oy) = ((n - w) / 2, (n - h) / 2);
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    if (w as u32, h as u32) == (p.w, p.h) {
        for y in 0..h {
            let at = ((y + oy) * n + ox) * 4;
            out[at..at + w * 4].copy_from_slice(&p.px[y * w * 4..(y + 1) * w * 4]);
        }
    } else {
        let q = shrink(&p, w, h);
        for y in 0..h {
            for x in 0..w {
                let (i, o) = ((y * w + x) * 4, ((y + oy) * n + x + ox) * 4);
                let a = byte(q[i + 3]);
                for c in 0..3 {
                    out[o + c] = byte(q[i + c]).min(a);
                }
                out[o + 3] = a;
            }
        }
    }
    Some((px, px, out))
}

// one thread for everything the shell can be slow at
pub fn worker(out: Sender<Msg>) -> Sender<Job> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        com();
        while let Ok(j) = rx.recv() {
            let m = match j {
                Job::List(tucked) => Msg::List(scan(&tucked)),
                Job::Apps => Msg::Apps(apps()),
                Job::Wall(was) => match wall_load(&was) {
                    Ok(w) => Msg::Wall(Box::new(w)),
                    Err(e) if e.code() == LATER => Msg::Later,
                    _ => continue,
                },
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
    let p = |s: &HSTRING| {
        if s.is_empty() {
            PCWSTR::null()
        } else {
            PCWSTR(s.as_ptr())
        }
    };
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

// whichever one this PC uses: a program that took over taskmgr.exe is put in front of it by Windows itself
pub fn sys_tasks() {
    go(|| {
        run("", "taskmgr.exe", "");
    });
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

pub fn bin(l: Vec<String>, tucked: bool) {
    go(move || {
        if tucked {
            // they would come back from the bin hidden
            tuck(&l, false, true);
        }
        for path in &l {
            op(FO_DELETE, path, "");
        }
        crate::post(crate::WM_LIST, 0, 0);
    });
}

// takes icons off the desktop without moving their files, or puts them back
pub fn tuck(keys: &[String], on: bool, ask: bool) {
    use windows::Win32::Storage::FileSystem::*;
    let mut denied = vec![];
    let mut own = false;
    for k in keys {
        if let Some(id) = k.strip_prefix("::") {
            let path = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\HideDesktopIcons\\NewStartPanel");
            let v = on as u32;
            unsafe {
                let _ = RegSetKeyValueW(HKEY_CURRENT_USER, path, &HSTRING::from(id), REG_DWORD.0, Some(&v as *const _ as _), 4);
            }
            own = true;
            continue;
        }
        let f = HSTRING::from(k.as_str());
        unsafe {
            let a = GetFileAttributesW(&f);
            if a == INVALID_FILE_ATTRIBUTES {
                continue;
            }
            // hidden and system, so it's gone for those who like to see hidden files too
            let n = if on { a | 6 } else { a & !6 };
            if n == a {
                continue;
            }
            match SetFileAttributesW(&f, FILE_FLAGS_AND_ATTRIBUTES(n)) {
                Err(e) if e.code() == E_ACCESSDENIED => denied.push(k.clone()),
                Err(e) => crate::log(&format!("tuck {k}: {e}")),
                _ => {
                    // told that it's gone or new, Explorer changes just that one icon instead of showing it faded
                    let ev = match (on, a & FILE_ATTRIBUTE_DIRECTORY.0 != 0) {
                        (true, true) => SHCNE_RMDIR,
                        (true, _) => SHCNE_DELETE,
                        (_, true) => SHCNE_MKDIR,
                        _ => SHCNE_CREATE,
                    };
                    SHChangeNotify(ev, SHCNF_PATHW | SHCNF_FLUSH, Some(f.as_ptr() as _), None);
                }
            }
        }
    }
    // icons for everyone on this PC belong to the administrator
    if ask && !denied.is_empty() {
        let l: Vec<String> = denied.iter().map(|k| format!("\"{k}\"")).collect();
        run("runas", &exe().to_string_lossy(), &format!("{} {}", if on { "--tuck" } else { "--untuck" }, l.join(" ")));
    }
    if own {
        refresh();
    }
}
fn refresh() {
    if let Some(v) = list().and_then(|l| unsafe { GetParent(l).ok() }) {
        unsafe {
            let _ = PostMessageW(Some(v), WM_COMMAND, WPARAM(0x7103), LPARAM(0));
        }
    }
}

// is there nothing but the desktop at that point
pub fn bare(p: POINT) -> bool {
    unsafe {
        let mut b = [0u16; 32];
        let n = GetClassNameW(GetAncestor(WindowFromPoint(p), GA_ROOT), &mut b) as usize;
        matches!(String::from_utf16_lossy(&b[..n]).as_str(), "Progman" | "WorkerW")
    }
}

// --- where the icons are on the desktop

// where they were before all of them were hidden, and the screen that was on
static HID: Mutex<Option<(RECT, Spots)>> = Mutex::new(None);
// one at a time, or they'd take each other's half done work for how it should be
pub static ORDER: Mutex<()> = Mutex::new(());

// paths in small letters
pub type Spots = Vec<(String, (i32, i32))>;

fn view() -> Result<IShellView> {
    unsafe {
        let all: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let (none, mut h) = (VARIANT::default(), 0);
        let d = all.FindWindowSW(&VARIANT::from(0i32), &none, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        d.cast::<IServiceProvider>()?.QueryService::<IShellBrowser>(&SID_STopLevelBrowser)?.QueryActiveShellView()
    }
}

// the names in here have to be freed
fn each(v: &IFolderView) -> Vec<(String, POINT, *mut ITEMIDLIST)> {
    let mut out = vec![];
    unsafe {
        for i in 0..v.ItemCount(SVGIO_ALLVIEW).unwrap_or(0) {
            let Ok(id) = v.Item(i) else { continue };
            // on the desktop these are whole names already
            let name = SHCreateItemFromIDList::<IShellItem>(id).and_then(|q| q.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).map(|p| take(p).to_lowercase());
            match (name, v.GetItemPosition(id)) {
                (Ok(k), Ok(p)) => out.push((k, p, id)),
                _ => CoTaskMemFree(Some(id as _)),
            }
        }
    }
    out
}

pub fn places() -> Spots {
    let l = view().and_then(|v| v.cast::<IFolderView>()).map_or(vec![], |v| each(&v));
    l.into_iter()
        .map(|(k, p, id)| {
            unsafe { CoTaskMemFree(Some(id as _)) };
            (k, (p.x, p.y))
        })
        .collect()
}
// where they were before they were hidden, or where they are
pub fn before() -> Spots {
    match &*HID.lock().unwrap() {
        Some((v, l)) if !shown() && *v == screen() => l.clone(),
        _ => places(),
    }
}

// puts icons back; Explorer needs a moment to notice those that just came, and finds places of its own for them
pub fn arrange(want: Spots, tries: usize) {
    let (mut last, mut same) = (0, 0);
    for i in 0..tries {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        let Ok(v) = view().and_then(|v| v.cast::<IFolderView>()) else { continue };
        let all = each(&v);
        let (mut ids, mut at) = (vec![], vec![]);
        for (k, p, id) in &all {
            if let Some((_, w)) = want.iter().find(|w| w.0 == *k).filter(|w| (w.1 .0 - p.x).abs().max((w.1 .1 - p.y).abs()) > 2) {
                ids.push(*id as *const ITEMIDLIST);
                at.push(POINT { x: w.0, y: w.1 });
            }
        }
        if !ids.is_empty() {
            if let Err(e) = unsafe { v.SelectAndPositionItems(ids.len() as u32, ids.as_ptr(), Some(at.as_ptr()), SVSI_POSITIONITEM.0 as u32) } {
                crate::log(&format!("arrange: {e}"));
            }
        }
        let there = want.iter().all(|w| all.iter().any(|a| a.0 == w.0));
        all.iter().for_each(|a| unsafe { CoTaskMemFree(Some(a.2 as _)) });
        // when Explorer keeps them in order itself it's not going to work
        same = if !ids.is_empty() && ids.len() == last { same + 1 } else { 0 };
        last = ids.len();
        if there && (ids.is_empty() || same > 2) {
            break;
        }
    }
    // hidden meanwhile, it was before they were where they belong
    if let Some((_, l)) = &mut *HID.lock().unwrap() {
        l.retain(|a| !want.iter().any(|w| w.0 == a.0));
        l.extend(want);
    }
}

// icons that came back go where they were let go
pub fn lay(l: Vec<(String, i32, i32)>) {
    go(move || unsafe {
        let put = |key: &str, x: i32, y: i32| -> Result<()> {
            let v = view()?;
            let mut p = POINT { x, y };
            let _ = ScreenToClient(v.GetWindow()?, &mut p);
            let mut id = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(key), None, &mut id, 0, None)?;
            let child = ILFindLastID(id) as *const ITEMIDLIST;
            let r = v.cast::<IFolderView>()?.SelectAndPositionItems(1, &child, Some(&p), SVSI_POSITIONITEM.0 as u32);
            CoTaskMemFree(Some(id as _));
            r
        };
        // Explorer has to notice them first
        for _ in 0..4 {
            std::thread::sleep(Duration::from_millis(220));
            for (k, x, y) in &l {
                if let Err(e) = put(k, *x, *y) {
                    crate::log(&format!("lay: {e}"));
                }
            }
        }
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

// every app in the Start menu
fn apps() -> Vec<Ent> {
    let all = || -> Result<Vec<Ent>> {
        unsafe {
            let e: IEnumShellItems = item("shell:AppsFolder")?.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems)?;
            let mut out = vec![];
            let mut one = [None];
            while e.Next(&mut one, None).is_ok() {
                let Some(i) = one[0].take() else { break };
                if let (Ok(k), Ok(n)) = (i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING), i.GetDisplayName(SIGDN_NORMALDISPLAY)) {
                    out.push(Ent { key: format!("{APPS}{}", take(k)), name: take(n) });
                }
            }
            Ok(out)
        }
    };
    let mut l = all().unwrap_or_default();
    l.sort_by_key(|e| e.name.to_lowercase());
    l.dedup_by(|a, b| a.name == b.name);
    l
}
pub const APPS: &str = "shell:AppsFolder\\";

// asks for files, or for folders
pub fn browse(h: isize, folders: bool) -> Vec<String> {
    let ask = || -> Result<Vec<String>> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let how = d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS;
            d.SetOptions(if folders { how | FOS_PICKFOLDERS } else { how })?;
            d.SetTitle(if folders { w!("Add A Folder To The Dock") } else { w!("Add Files To The Dock") })?;
            d.SetOkButtonLabel(w!("Add"))?;
            d.Show(Some(HWND(h as _)))?;
            let l = d.GetResults()?;
            Ok((0..l.GetCount()?).filter_map(|i| l.GetItemAt(i).and_then(|i| i.GetDisplayName(SIGDN_FILESYSPATH)).ok()).map(|p| take(p)).collect())
        }
    };
    ask().unwrap_or_default()
}

// where each of them goes on the desktop: what's there already stays, the rest gets a shortcut
pub fn spots(l: &[String]) -> Vec<(String, PathBuf)> {
    let (d, all) = (folder(&FOLDERID_Desktop), folder(&FOLDERID_PublicDesktop));
    let mut out: Vec<(String, PathBuf)> = vec![];
    for k in l {
        let p = Path::new(k);
        if p.parent().is_some_and(|q| q == d || q == all) {
            out.push((k.clone(), p.into()));
            continue;
        }
        let ext = p.extension().map_or(String::new(), |e| e.to_string_lossy().to_lowercase());
        let own = !k.starts_with(APPS);
        let name = match p.file_stem() {
            Some(s) if own && !p.is_dir() => s.to_string_lossy().into_owned(),
            _ => names(k).unwrap_or("Shortcut".into()),
        };
        let name: String = name.chars().map(|c| if "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
        let ext = if own && ext == "url" { "url" } else { "lnk" };
        let to = (1..999).map(|i| d.join(if i == 1 { format!("{}.{ext}", name.trim()) } else { format!("{} ({i}).{ext}", name.trim()) }));
        if let Some(to) = to.into_iter().find(|t| !t.exists() && !out.iter().any(|o| o.1 == *t)) {
            out.push((k.clone(), to));
        }
    }
    out
}

pub fn shortcut(k: &str, to: &Path) {
    let make = || -> Result<()> {
        let p = Path::new(k);
        if p == to {
            return Ok(());
        }
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) && p.is_file() {
            return std::fs::copy(p, to).map(|_| ()).map_err(|e| e.into());
        }
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
            SHParseDisplayName(&HSTRING::from(k), None::<&IBindCtx>, &mut id, 0, None)?;
            let r = l.SetIDList(id);
            CoTaskMemFree(Some(id as _));
            r?;
            if let Some(d) = p.parent().filter(|_| p.is_file()) {
                l.SetWorkingDirectory(&HSTRING::from(d.as_os_str()))?;
            }
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(to.as_os_str()), true)
        }
    };
    if let Err(e) = make() {
        crate::log(&format!("shortcut to {k}: {e}"));
    }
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
