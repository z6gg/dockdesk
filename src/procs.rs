// what runs on this PC: one call to the kernel gets every process at once, no handle for each
use crate::desk::{self, Msg};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindowVisible, WindowFromPoint};

#[derive(Clone, Debug, Default)]
pub struct Proc {
    pub pid: u32,
    pub up: u32,
    pub exe: String,
    pub name: String,
    pub path: String,
    pub cpu: f32,
    pub mem: f32,
    pub disk: f32,
    pub gpu: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Snap {
    pub all: Vec<Proc>,
    pub cpu: f32,
    pub mem: f32,
    pub disk: f32,
    pub gpu: f32,
    // MB in the machine
    pub ram: f32,
}

// ending one of these takes Windows down with it
const CORE: [&str; 11] =
    ["system", "registry", "memory compression", "secure system", "csrss.exe", "wininit.exe", "smss.exe", "services.exe", "lsass.exe", "winlogon.exe", "lsaiso.exe"];

pub fn core(exe: &str) -> bool {
    CORE.contains(&exe.to_lowercase().as_str())
}

struct Seen {
    born: i64,
    cpu: i64,
    io: i64,
    path: String,
    name: String,
    soft: f32,
}

fn path(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut b = [0u16; 1024];
        let mut n = 1024;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        if ok.is_ok() {
            String::from_utf16_lossy(&b[..n as usize])
        } else {
            String::new()
        }
    }
}

struct Gpu {
    q: PDH_HQUERY,
    c: PDH_HCOUNTER,
}

impl Gpu {
    fn new() -> Option<Self> {
        unsafe {
            let (mut q, mut c) = (PDH_HQUERY::default(), PDH_HCOUNTER::default());
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                return None;
            }
            if PdhAddEnglishCounterW(q, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut c) != 0 {
                PdhCloseQuery(q);
                return None;
            }
            Some(Self { q, c })
        }
    }
    // for each process the engine it uses most, and the busiest engine of all
    fn read(&self) -> (HashMap<u32, f32>, f32) {
        let (mut by, mut eng) = (HashMap::new(), HashMap::<String, f32>::new());
        unsafe {
            let (mut size, mut n) = (0, 0);
            if PdhCollectQueryData(self.q) != 0 || PdhGetFormattedCounterArrayW(self.c, PDH_FMT_DOUBLE, &mut size, &mut n, None) != PDH_MORE_DATA {
                return (by, 0.0);
            }
            // u64s for the alignment
            let mut b = vec![0u64; size as usize / 8 + 1];
            if PdhGetFormattedCounterArrayW(self.c, PDH_FMT_DOUBLE, &mut size, &mut n, Some(b.as_mut_ptr() as _)) != 0 {
                return (by, 0.0);
            }
            for i in std::slice::from_raw_parts(b.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, n as usize) {
                let v = i.FmtValue.Anonymous.doubleValue as f32;
                if v < 0.05 {
                    continue;
                }
                // pid_1234_luid_0x..._phys_0_eng_3_engtype_3D
                let s = i.szName.to_string().unwrap_or_default();
                let mut p = s.splitn(3, '_');
                let (Some(_), Some(pid), Some(rest)) = (p.next(), p.next(), p.next()) else {
                    continue;
                };
                let e: &mut f32 = by.entry(pid.parse().unwrap_or(0)).or_insert(0.0);
                *e = e.max(v);
                *eng.entry(rest.to_string()).or_default() += v;
            }
        }
        (by, eng.values().fold(0.0f32, |a, b| a.max(*b)).min(100.0))
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.q);
        }
    }
}

fn times() -> (i64, i64) {
    let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    let n = |f: FILETIME| (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64;
    (n(k) + n(u), n(i))
}

// runs until the flag goes down
// can any of it be seen; when it's covered nobody needs the numbers
fn shown(h: isize) -> bool {
    if crate::quiet() {
        return true;
    }
    let h = HWND(h as _);
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut r);
        let (xs, ys) = ([r.left + 24, (r.left + r.right) / 2, r.right - 24], [r.top + 24, (r.top + r.bottom) / 2, r.bottom - 24]);
        IsWindowVisible(h).as_bool() && xs.iter().any(|x| ys.iter().any(|y| WindowFromPoint(POINT { x: *x, y: *y }) == h))
    }
}

pub fn watch(tx: Sender<Msg>, on: Arc<AtomicBool>, h: isize) {
    std::thread::spawn(move || {
        desk::com();
        let gpu = Gpu::new();
        let mut seen: HashMap<u32, Seen> = HashMap::new();
        let mut buf = vec![0u64; 1 << 16];
        let (mut t0, mut i0) = times();
        let mut at = Instant::now();
        let mut first = true;
        while on.load(Relaxed) {
            let mut s = Snap::default();
            let (t1, i1) = times();
            let total = (t1 - t0).max(1) as f32;
            s.cpu = (1.0 - (i1 - i0) as f32 / total).clamp(0.0, 1.0) * 100.0;
            (t0, i0) = (t1, i1);
            let secs = at.elapsed().as_secs_f32().max(0.05);
            at = Instant::now();
            let (by, g) = gpu.as_ref().map(|g| g.read()).unwrap_or_default();
            s.gpu = g;
            unsafe {
                let mut n = 0;
                while NtQuerySystemInformation(SystemProcessInformation, buf.as_mut_ptr() as _, buf.len() as u32 * 8, &mut n) == STATUS_INFO_LENGTH_MISMATCH {
                    buf.resize(n as usize / 8 + 8192, 0);
                }
                let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                let _ = GlobalMemoryStatusEx(&mut m);
                s.ram = m.ullTotalPhys as f32 / 1048576.0;
                s.mem = m.dwMemoryLoad as f32;

                let mut p = buf.as_ptr() as *const u8;
                let mut live = vec![];
                loop {
                    // fields of SYSTEM_PROCESS_INFORMATION by their place on x64; the header only names a few of them
                    let q = |o: usize| *(p.add(o) as *const i64);
                    let d = |o: usize| *(p.add(o) as *const u32);
                    let pid = q(80) as u32;
                    if pid != 0 {
                        live.push(pid);
                        let (cpu, io, born) = (q(40) + q(48), q(232) + q(240), q(32));
                        let len = *(p.add(56) as *const u16) as usize / 2;
                        let exe = if len > 0 { String::from_utf16_lossy(std::slice::from_raw_parts(q(64) as *const u16, len)) } else { "System".into() };
                        if seen.get(&pid).is_none_or(|e| e.born != born) {
                            let path = path(pid);
                            let name = desk::describe(&path).filter(|_| !path.is_empty()).unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());
                            seen.insert(pid, Seen { born, cpu, io, path, name, soft: 0.0 });
                        }
                        let e = seen.get_mut(&pid).unwrap();
                        let c = (cpu - e.cpu).max(0) as f32 / total * 100.0;
                        // smoothed a little, or the list never sits still
                        e.soft = if first { c } else { e.soft * 0.35 + c * 0.65 };
                        let disk = (io - e.io).max(0) as f32 / secs / 1048576.0;
                        (e.cpu, e.io) = (cpu, io);
                        s.disk += disk;
                        s.all.push(Proc {
                            pid,
                            up: q(88) as u32,
                            exe,
                            name: e.name.clone(),
                            path: e.path.clone(),
                            cpu: e.soft,
                            mem: q(8) as f32 / 1048576.0,
                            disk,
                            gpu: by.get(&pid).copied().unwrap_or(0.0),
                        });
                    }
                    if d(0) == 0 {
                        break;
                    }
                    p = p.add(d(0) as usize);
                }
                seen.retain(|k, _| live.contains(k));
            }
            if tx.send(Msg::Procs(s)).is_err() {
                return;
            }
            crate::wake();
            // the first numbers need something to compare with, so the second look comes soon
            let wait = if first { 250 } else { 1000 };
            first = false;
            for _ in 0..wait / 50 {
                if !on.load(Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            while on.load(Relaxed) && !shown(h) {
                std::thread::sleep(Duration::from_millis(300));
            }
        }
    });
}

fn end(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) else {
            return false;
        };
        let ok = TerminateProcess(h, 1).is_ok();
        let _ = CloseHandle(h);
        ok
    }
}

// what this user may not end is asked for once more as administrator
pub fn kill(pids: Vec<u32>, ask: bool) {
    let left: Vec<String> = pids.into_iter().filter(|p| !end(*p)).map(|p| p.to_string()).collect();
    if !left.is_empty() && ask {
        desk::run("runas", &desk::exe().to_string_lossy(), &format!("--kill {}", left.join(",")));
    }
}
