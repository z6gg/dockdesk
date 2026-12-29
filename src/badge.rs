// the app's icon: two docks at a right angle, drawn in the background style and color in use
use crate::cfg::*;
use crate::gfx::{hex, lum};
use crate::ui::{hsv, unhsv};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type V = [f32; 3];

fn mix(a: V, b: V, t: f32) -> V {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn sd(x: f32, y: f32, r: [f32; 4], k: f32) -> f32 {
    let (qx, qy) = ((x - r[0] - r[2] / 2.0).abs() - r[2] / 2.0 + k, (y - r[1] - r[3] / 2.0).abs() - r[3] / 2.0 + k);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - k
}

pub struct Skin {
    pub mode: usize,
    pub color: u32,
    pub op: f32,
    pub acc: Option<u32>,
}

impl Skin {
    pub fn of(c: &Cfg) -> Self {
        let k = c.look();
        Self { mode: c.mode, color: k.color, op: k.opacity, acc: c.acc_on.then(|| if c.acc_win { crate::desk::accent() } else { c.acc }) }
    }
}

// straight BGRA
pub fn paint(n: usize, k: &Skin) -> Vec<u8> {
    let rgb = |c: u32| {
        let c = hex(c, 1.0);
        [c[0], c[1], c[2]]
    };
    let un = |h: f32, s: f32, v: f32| rgb(unhsv(h.rem_euclid(1.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0)));
    let (d, dark, white) = (rgb(k.color), lum(k.color) < 0.5, [1.0; 3]);
    let acc = k.acc.map(rgb);
    let (h, s, v) = hsv(k.acc.unwrap_or(k.color));
    let grey = s < 0.18;
    let hu = if grey { 0.66 } else { h };
    // the tile is picked so the docks on it stand out
    let (c1, c2) = if k.mode == SOLID {
        match (acc.is_some(), dark) {
            (true, true) => (un(h, s * 0.75, v.max(0.95)), un(h + 0.03, s, (v * 0.85).max(0.62))),
            (true, _) => (un(h, s, 0.5), un(h + 0.03, s, 0.28)),
            (_, true) => (un(h, s * if grey { 0.15 } else { 0.3 }, 0.98), un(h, s * if grey { 0.4 } else { 0.55 }, 0.8)),
            _ => (un(h, s * 0.8, 0.34), un(h, s * 0.9, 0.17)),
        }
    } else {
        let q = if k.mode == GLASS { 1.0 } else { 0.85 };
        (un(hu - 0.1, 0.55 * q, 1.0), un(hu + 0.1, 0.72 * q, 0.8))
    };
    let (b1, b2) = (un(hu + 0.2, 0.6, 1.0), un(hu - 0.16, 0.6, 1.0));
    let back = |u: f32, w: f32| {
        let c = mix(c1, c2, ((u + w) / 2.0).clamp(0.0, 1.0));
        if k.mode == SOLID {
            return c;
        }
        let g = |x: f32, y: f32, f: f32| (-((u - x).powi(2) + (w - y).powi(2)) * f).exp();
        mix(mix(c, b1, g(0.8, 0.78, 9.0) * 0.75), b2, g(0.1, 0.75, 10.0) * 0.5)
    };
    let small = n <= 24;
    let (t, i, gap, r) = if small { (0.25, 0.13, 0.08, 0.07) } else { (0.225, 0.165, 0.06, 0.072) };
    let docks = [[i, i, 1.0 - 2.0 * i, t], [i, i + t + gap, t, 1.0 - 2.0 * i - t - gap]];
    let mut it = vec![];
    if !small {
        let z = 0.105;
        let p = (t - z) / 2.0;
        let (w, hh) = (1.0 - 2.0 * i - 2.0 * p - z, docks[1][3] - 2.0 * p - z);
        it.extend((0..4).map(|j| [i + p + w * j as f32 / 3.0, i + p, z, z]));
        it.extend((0..2).map(|j| [i + p, docks[1][1] + p + hh * j as f32, z, z]));
    }
    let f = n as f32;
    let aa = |d: f32| (0.5 - d * f).clamp(0.0, 1.0);
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (u, w) = ((x as f32 + 0.5) / f, (y as f32 + 0.5) / f);
            let tile = sd(u, w, [0.02, 0.02, 0.96, 0.96], 0.225);
            let mut c = mix(back(u, w), white, (1.0 - (tile * f + 1.0).abs()).clamp(0.0, 1.0) * 0.18);
            for q in &docks {
                let sh = (1.0 - sd(u, w - 0.018, *q, r).max(0.0) / 0.05).clamp(0.0, 1.0);
                c = mix(c, [0.0; 3], sh * sh * if k.mode == GLASS { 0.16 } else { 0.22 });
                let e = sd(u, w, *q, r);
                let a = aa(e);
                if a <= 0.0 {
                    continue;
                }
                let (mx, my) = (q[0] + q[2] / 2.0, q[1] + q[3] / 2.0);
                let o = match k.mode {
                    SOLID => mix(d, if dark { white } else { [0.0; 3] }, ((0.5 - w) * 0.12).clamp(0.0, 1.0)),
                    ACRYLIC => mix(back(0.5 + (u - 0.5) * 0.6, 0.5 + (w - 0.5) * 0.6), d, k.op.clamp(0.45, 0.9)),
                    _ => {
                        let t = (1.0 + e / 0.05).clamp(0.0, 1.0).powi(2) * 1.6;
                        mix(mix(back(u - (u - mx) * t, w - (w - my) * t), white, 0.26), d, (k.op * 0.9).clamp(0.08, 0.7))
                    }
                };
                let line = (1.0 - (e * f + 0.8).abs() / (f / 90.0).max(1.0)).clamp(0.0, 1.0);
                let ink = k.mode == SOLID && !dark;
                let g = match k.mode {
                    GLASS => 0.25 + 0.65 * ((u - mx) / q[2] + (w - my) / q[3]).abs(),
                    _ if ink => 0.11,
                    _ => 0.22,
                };
                c = mix(c, mix(o, if ink { [0.0; 3] } else { white }, line * g), a);
            }
            for (j, q) in it.iter().enumerate() {
                let a = aa(sd(u, w, *q, 0.03));
                if a > 0.0 {
                    let o = if k.mode == GLASS || dark { white } else { [0.09, 0.09, 0.11] };
                    let o = if let (0, Some(x)) = (j, acc) { mix(x, white, 0.25) } else { o };
                    c = mix(c, o, a * if j == 0 { 0.96 } else { 0.5 });
                }
            }
            let j = (y * n + x) * 4;
            for m in 0..3 {
                out[j + m] = (c[2 - m] * 255.0).round() as u8;
            }
            out[j + 3] = (aa(tile) * 255.0).round() as u8;
        }
    }
    out
}

pub fn hicon(n: i32, k: &Skin) -> Option<HICON> {
    let px = paint(n as usize, k);
    unsafe {
        let mut bits = std::ptr::null_mut();
        let col = CreateDIBSection(None, &crate::desk::dib(n, n), DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
        let mask = CreateBitmap(n, n, 1, 1, None);
        let i = CreateIconIndirect(&ICONINFO { fIcon: TRUE, hbmMask: mask, hbmColor: col, ..Default::default() });
        let _ = DeleteObject(col.into());
        let _ = DeleteObject(mask.into());
        i.ok()
    }
}

// the .ico for the program itself, and one of each kind to look at
pub fn files(dir: &std::path::Path) {
    let all = [
        (SOLID, 0x1b1b1f, 1.0, None),
        (SOLID, 0xf4f4f6, 1.0, None),
        (SOLID, 0x1f2a44, 1.0, Some(0x4c8dff)),
        (ACRYLIC, 0x1b1b1f, 0.6, None),
        (ACRYLIC, 0x173a34, 0.6, None),
        (GLASS, 0x1b1b1f, 0.16, None),
        (GLASS, 0xffffff, 0.2, Some(0xff7a59)),
    ];
    for (i, (mode, color, op, acc)) in all.into_iter().enumerate() {
        let k = Skin { mode, color, op, acc };
        let sizes = [16usize, 20, 24, 32, 40, 48, 64, 128, 256];
        let mut head = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
        let mut body = vec![];
        for n in sizes {
            let px = paint(n, &k);
            let mask = n.div_ceil(32) * 4 * n;
            let len = 40 + px.len() + mask;
            let at = 6 + 16 * sizes.len() + body.len();
            head.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            head.extend((len as u32).to_le_bytes());
            head.extend((at as u32).to_le_bytes());
            for v in [40u32, n as u32, n as u32 * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                body.extend(v.to_le_bytes());
            }
            for row in px.chunks(n * 4).rev() {
                body.extend(row);
            }
            body.extend(vec![0u8; mask]);
        }
        head.extend(body);
        let _ = std::fs::write(dir.join(format!("icon{i}.ico")), head);
    }
}
