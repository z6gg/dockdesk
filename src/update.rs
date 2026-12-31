// looks for a newer version on GitHub, and puts it in the place of this one
use crate::desk;
use serde_json::Value;
use std::ffi::c_void;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows::Win32::System::Registry::*;

pub const HOME: &str = "https://github.com/z6gg/dockdesk";
const FEED: &str = "https://api.github.com/repos/z6gg/dockdesk/releases/latest";
const ASSET: &str = "DockDesk.exe";
// what the setup calls itself in the list of installed apps
const APP: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{7C0E5B0A-3E0B-4B57-9C55-D0C4DE5C0001}_is1";

pub type Res<T> = Result<T, &'static str>;

#[derive(Clone)]
pub struct New {
    pub ver: String,
    // what's new in it, a line each
    pub notes: Vec<String>,
    url: String,
    sha: String,
    size: usize,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum St {
    #[default]
    Idle,
    Checking,
    Latest,
    // how much of it is here
    Loading(f32),
    Failed(&'static str),
}

#[derive(Clone, Default)]
pub struct Up {
    pub new: Option<New>,
    pub st: St,
}

pub fn ver() -> String {
    // for tests: be an older one
    std::env::var("DOCKDESK_VER").ok().filter(|_| crate::quiet() || std::env::var("DOCKDESK_SLOW").is_ok()).unwrap_or(env!("CARGO_PKG_VERSION").into())
}

pub fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| -> Vec<u32> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    n(a) > n(b)
}

// closes itself
struct H(*mut c_void);
impl H {
    fn some(self) -> Option<Self> {
        (!self.0.is_null()).then_some(self)
    }
}
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

fn get(url: &str, mut seen: impl FnMut(usize)) -> Option<Vec<u8>> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    unsafe {
        let s = H(WinHttpOpen(w!("DockDesk"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0)).some()?;
        let _ = WinHttpSetTimeouts(s.0, 10_000, 15_000, 15_000, 30_000);
        let c = H(WinHttpConnect(s.0, &HSTRING::from(host), 443, 0)).some()?;
        let q =
            H(WinHttpOpenRequest(c.0, w!("GET"), &HSTRING::from(format!("/{path}")), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE)).some()?;
        WinHttpSendRequest(q.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(q.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut())
            .ok()?;
        if code != 200 {
            crate::log(&format!("update: {code} from {host}"));
            return None;
        }
        let (mut out, mut b) = (vec![], vec![0u8; 1 << 16]);
        loop {
            WinHttpReadData(q.0, b.as_mut_ptr() as _, b.len() as u32, &mut n).ok()?;
            if n == 0 {
                return Some(out);
            }
            out.extend(&b[..n as usize]);
            seen(out.len());
        }
    }
}

// a line of the changelog
pub enum Line {
    Ver(String),
    Part(String),
    // its bold start, and the rest
    Item(String, String),
}

// everything after that version, or just this one
pub fn changes(was: &str) -> Vec<Line> {
    let (me, mut on, mut out) = (ver(), false, vec![]);
    for l in include_str!("../CHANGELOG.md").lines().map(str::trim) {
        if let Some(v) = l.strip_prefix("## ") {
            on = v == me || !was.is_empty() && newer(v, was) && newer(&me, v);
            if on {
                out.push(Line::Ver(v.into()));
            }
        } else if !on {
        } else if let Some(t) = l.strip_prefix("### ") {
            out.push(Line::Part(t.into()));
        } else if let Some(t) = l.strip_prefix("- ") {
            let (a, b) = t.strip_prefix("**").and_then(|b| b.split_once("**")).unwrap_or(("", t));
            out.push(Line::Item(a.trim_end_matches('.').into(), b.trim().into()));
        }
    }
    out
}

// the lines of the list, only their bold start when they have one
fn notes(md: &str) -> Vec<String> {
    md.lines()
        .filter_map(|l| l.trim().strip_prefix("- "))
        .map(|l| l.strip_prefix("**").and_then(|b| b.split_once("**")).map_or(l, |b| b.0).replace(['*', '`'], "").trim_end_matches('.').to_string())
        .collect()
}

pub fn check() -> Res<Option<New>> {
    let b = get(FEED, |_| {}).ok_or("GitHub can't be reached right now")?;
    let v: Value = serde_json::from_slice(&b).map_err(|_| "GitHub sent something unexpected")?;
    let new = v["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
    if !newer(&new, &ver()) {
        return Ok(None);
    }
    let a = v["assets"].as_array().and_then(|l| l.iter().find(|a| a["name"] == ASSET));
    Ok(a.and_then(|a| {
        Some(New {
            ver: new,
            notes: notes(v["body"].as_str().unwrap_or("")),
            url: a["browser_download_url"].as_str()?.into(),
            sha: a["digest"].as_str()?.strip_prefix("sha256:")?.into(),
            size: a["size"].as_u64()? as usize,
        })
    }))
}

// a program that runs can't be written over, but it can be called something else
pub fn swap(n: &New, seen: impl Fn(f32)) -> Res<()> {
    let b = get(&n.url, |l| seen(l as f32 / n.size.max(1) as f32)).ok_or("The download stopped. Try again")?;
    let mut h = [0u8; 32];
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &b, &mut h);
    }
    if h.iter().map(|b| format!("{b:02x}")).collect::<String>() != n.sha {
        return Err("The download was damaged. Try again");
    }
    let me = desk::exe();
    let (new, old) = (me.with_extension("new"), me.with_extension("old"));
    let e = "There's no permission to write where DockDesk is";
    std::fs::write(&new, &b).map_err(|_| e)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).map_err(|_| e)?;
    if std::fs::rename(&new, &me).is_err() {
        let _ = std::fs::rename(&old, &me);
        return Err(e);
    }
    if me.with_file_name("unins000.exe").exists() && desk::reg_str(HKEY_CURRENT_USER, APP, "DisplayVersion").is_some() {
        let v = HSTRING::from(&n.ver);
        unsafe {
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APP), w!("DisplayVersion"), REG_SZ.0, Some(v.as_ptr() as _), (v.len() as u32 + 1) * 2);
        }
    }
    Ok(())
}

// what the last update left behind
pub fn tidy() {
    let _ = std::fs::remove_file(desk::exe().with_extension("old"));
}
