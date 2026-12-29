// shake the dock hard enough and its icons come loose
use crate::gfx::R;

pub struct Body {
    pub key: String,
    pub x: f32,
    pub y: f32,
    pub a: f32,
    vx: f32,
    vy: f32,
    va: f32,
    // through the wall, on its way off the screen
    pub out: bool,
}

pub struct Fall {
    pub all: Vec<Body>,
    // how long the dock has been still
    pub calm: f32,
    rad: f32,
    seed: u32,
}

const G: f32 = 2600.0;

impl Fall {
    pub fn new(at: Vec<(String, f32, f32)>, rad: f32, v: (f32, f32)) -> Self {
        let mut f = Self { all: vec![], calm: 0.0, rad, seed: 0x9e3779b9 ^ (at.len() as u32 * 7919) };
        for (key, x, y) in at {
            let (a, b, c) = (f.rand() - 0.5, f.rand(), f.rand() - 0.5);
            f.all.push(Body { key, x, y, a: 0.0, vx: v.0 * 0.5 + a * 500.0, vy: v.1 * 0.5 - b * 500.0, va: c * 14.0, out: false });
        }
        f
    }
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16777216.0
    }

    // box: the dock's inside; v: how fast it moves; end: below the screen
    pub fn step(&mut self, dt: f32, inside: R, v: (f32, f32), end: f32) {
        let n = (dt / 0.004).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.tick(h, inside, v, end);
        }
    }

    fn tick(&mut self, h: f32, b: R, v: (f32, f32), end: f32) {
        let k = self.rad;
        let (lo_x, hi_x, lo_y, hi_y) = (b.x + k, (b.right() - k).max(b.x + k), b.y + k, (b.bottom() - k).max(b.y + k));
        let most = self.all.len() * 2 / 5;
        let mut gone = self.all.iter().filter(|q| q.out).count();
        for i in 0..self.all.len() {
            let luck = self.rand();
            let q = &mut self.all[i];
            if q.out && q.y > end {
                (q.vx, q.vy, q.va) = (0.0, 0.0, 0.0);
                continue;
            }
            q.vy += G * h;
            q.x += q.vx * h;
            q.y += q.vy * h;
            q.a += q.va * h;
            if q.out {
                continue;
            }
            let mut hit = |x: &mut f32, vx: &mut f32, lo: f32, hi: f32, w: f32| {
                let to = x.clamp(lo, hi);
                if to == *x {
                    return 0.0;
                }
                let d = *vx - w;
                // only when it's going further in, not while the wall leaves it behind
                let into = if (*x < lo) == (d < 0.0) { d.abs() } else { 0.0 };
                if into > 0.0 {
                    *vx = w - d * if into > 60.0 { 0.38 } else { 0.0 };
                }
                *x = to;
                into
            };
            let a = hit(&mut q.x, &mut q.vx, lo_x, hi_x, v.0);
            let low = q.y > hi_y;
            let c = hit(&mut q.y, &mut q.vy, lo_y, hi_y, v.1);
            if a.max(c) > 1100.0 && gone < most && luck < 0.16 {
                // hard enough to break through
                q.out = true;
                gone += 1;
                q.x += (q.vx - v.0).signum() * -4.0;
                q.vy = q.vy.min(-200.0);
                continue;
            }
            if low {
                // rolls along the floor and slows down
                let f = (-5.0 * h).exp();
                q.vx = v.0 + (q.vx - v.0) * f;
                q.va += ((q.vx - v.0) / k - q.va) * (1.0 - (-14.0 * h).exp());
            }
        }
        for i in 0..self.all.len() {
            for j in i + 1..self.all.len() {
                let (l, r) = self.all.split_at_mut(j);
                let (p, q) = (&mut l[i], &mut r[0]);
                if p.out || q.out {
                    continue;
                }
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                let d = dx.hypot(dy).max(0.01);
                let over = 2.0 * k * 0.94 - d;
                if over <= 0.0 {
                    continue;
                }
                let (nx, ny) = (dx / d, dy / d);
                let m = over * 0.4;
                p.x -= nx * m;
                p.y -= ny * m;
                q.x += nx * m;
                q.y += ny * m;
                let rel = (q.vx - p.vx) * nx + (q.vy - p.vy) * ny;
                if rel < 0.0 {
                    let j = -rel * if rel < -60.0 { 0.62 } else { 0.5 };
                    p.vx -= nx * j;
                    p.vy -= ny * j;
                    q.vx += nx * j;
                    q.vy += ny * j;
                    let spin = ((q.vx - p.vx) * -ny + (q.vy - p.vy) * nx) / k * 0.06;
                    p.va += spin;
                    q.va += spin;
                }
            }
        }
    }
}
