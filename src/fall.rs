// shake the dock hard enough and its icons come loose. Square bodies with impulses solved at their contacts, after Box2D Lite;
// the dock is an open box, so what gets tossed high enough goes over the rim and falls off the screen
use crate::gfx::R;

pub struct Body {
    pub key: String,
    pub x: f32,
    pub y: f32,
    pub a: f32,
    v: [f32; 2],
    w: f32,
    // over the rim, on its way off the screen
    out: bool,
    gone: bool,
}

// a push along n on b, and the opposite on a; without a it's the dock that pushes
struct Hit {
    a: Option<usize>,
    b: usize,
    p: [f32; 2],
    n: [f32; 2],
    want: f32,
    jn: f32,
    jt: f32,
}

pub struct Fall {
    pub all: Vec<Body>,
    // how long the dock has been still
    pub calm: f32,
    // half an icon
    k: f32,
    seed: u32,
    was: Option<R>,
    hits: Vec<Hit>,
}

const G: f32 = 2800.0;
const RUB: f32 = 0.42;
const BOUNCE: f32 = 0.24;

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn corners(q: &Body, k: f32) -> [[f32; 2]; 4] {
    let (s, c) = q.a.sin_cos();
    [(-k, -k), (k, -k), (k, k), (-k, k)].map(|(x, y)| [q.x + x * c - y * s, q.y + x * s + y * c])
}

impl Fall {
    pub fn new(at: Vec<(String, f32, f32)>, k: f32) -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.subsec_nanos()) | 1;
        let mut f = Self { all: vec![], calm: 0.0, k, seed, was: None, hits: vec![] };
        for (key, x, y) in at {
            let (a, b) = (f.rand() - 0.5, f.rand() - 0.5);
            f.all.push(Body { key, x, y, a: a * 0.1, v: [a * 160.0, b * 160.0], w: b * 3.0, out: false, gone: false });
        }
        f
    }
    fn rand(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / 16777216.0
    }

    // b: the dock's inside, round: its corners, end: below the screen
    pub fn step(&mut self, dt: f32, b: R, round: f32, end: f32) {
        let was = self.was.replace(b).unwrap_or(b);
        let n = (dt * 240.0).ceil().max(1.0);
        let h = dt / n;
        let v = [(b.x - was.x) / dt, (b.y - was.y) / dt];
        for i in 1..=n as usize {
            let t = i as f32 / n;
            self.tick(h, R { x: was.x + (b.x - was.x) * t, y: was.y + (b.y - was.y) * t, ..b }, v, round, end);
        }
    }

    fn tick(&mut self, h: f32, b: R, wall: [f32; 2], round: f32, end: f32) {
        let k = self.k;
        for q in self.all.iter_mut().filter(|q| !q.gone) {
            q.v[1] += G * h;
            q.w *= 1.0 - 0.9 * h;
        }
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        for i in 0..self.all.len() {
            if self.all[i].gone {
                continue;
            }
            if !self.all[i].out {
                self.walls(i, b, wall, round, h, &mut hits);
            }
            for j in i + 1..self.all.len() {
                self.pair(i, j, h, &mut hits);
            }
        }
        // each contact is solved again and again until they agree
        let (im, ii) = (1.0, 1.5 / (k * k));
        for _ in 0..8 {
            for c in &mut hits {
                let q = &self.all[c.b];
                let rb = [c.p[0] - q.x, c.p[1] - q.y];
                let mut v = [q.v[0] - q.w * rb[1], q.v[1] + q.w * rb[0]];
                let mut ra = [0.0; 2];
                if let Some(a) = c.a {
                    let o = &self.all[a];
                    ra = [c.p[0] - o.x, c.p[1] - o.y];
                    v = [v[0] - o.v[0] + o.w * ra[1], v[1] - o.v[1] - o.w * ra[0]];
                } else {
                    v = [v[0] - wall[0], v[1] - wall[1]];
                }
                let t = [-c.n[1], c.n[0]];
                let give = |d: [f32; 2]| {
                    let (x, y) = (rb[0] * d[1] - rb[1] * d[0], ra[0] * d[1] - ra[1] * d[0]);
                    1.0 / if c.a.is_some() { 2.0 * im + ii * (x * x + y * y) } else { im + ii * x * x }
                };
                let jn = (c.jn + (c.want - dot(v, c.n)) * give(c.n)).max(0.0);
                let jt = (c.jt - dot(v, t) * give(t)).clamp(-RUB * jn, RUB * jn);
                let (dn, dt) = (jn - c.jn, jt - c.jt);
                (c.jn, c.jt) = (jn, jt);
                let j = [c.n[0] * dn + t[0] * dt, c.n[1] * dn + t[1] * dt];
                let q = &mut self.all[c.b];
                q.v = [q.v[0] + j[0] * im, q.v[1] + j[1] * im];
                q.w += (rb[0] * j[1] - rb[1] * j[0]) * ii;
                if let Some(a) = c.a {
                    let o = &mut self.all[a];
                    o.v = [o.v[0] - j[0] * im, o.v[1] - j[1] * im];
                    o.w -= (ra[0] * j[1] - ra[1] * j[0]) * ii;
                }
            }
        }
        self.hits = hits;
        for q in self.all.iter_mut().filter(|q| !q.gone) {
            q.w = q.w.clamp(-26.0, 26.0);
            q.x += q.v[0] * h;
            q.y += q.v[1] * h;
            q.a += q.w * h;
            if !q.out && (q.x < b.x || q.x > b.right()) {
                if q.y < b.y {
                    q.out = true;
                } else {
                    q.x = q.x.clamp(b.x, b.right());
                }
            }
            q.gone = q.y > end;
        }
    }

    fn walls(&mut self, i: usize, b: R, wall: [f32; 2], round: f32, h: f32, hits: &mut Vec<Hit>) {
        let mut hard = 0.0f32;
        let q = &self.all[i];
        for p in corners(q, self.k) {
            // open at the top
            if p[1] < b.y {
                continue;
            }
            let mut add = |n: [f32; 2], deep: f32| {
                if deep <= 0.0 {
                    return;
                }
                let r = [p[0] - q.x, p[1] - q.y];
                let v = dot([q.v[0] - q.w * r[1] - wall[0], q.v[1] + q.w * r[0] - wall[1]], n);
                hits.push(Hit { a: None, b: i, p, n, want: want(v, deep, h), jn: 0.0, jt: 0.0 });
                if n[1] > -0.5 {
                    hard = hard.max(-v);
                }
            };
            let cy = b.bottom() - round;
            let cx = p[0].clamp(b.x + round, (b.right() - round).max(b.x + round));
            if p[1] > cy && cx != p[0] {
                let d = [p[0] - cx, p[1] - cy];
                let l = d[0].hypot(d[1]).max(0.01);
                add([-d[0] / l, -d[1] / l], l - round);
            } else {
                add([1.0, 0.0], b.x - p[0]);
                add([-1.0, 0.0], p[0] - b.right());
                add([0.0, -1.0], p[1] - b.bottom());
            }
        }
        // struck by a side it hops, now and then right out of the dock
        if hard > 320.0 && self.rand() < 0.22 {
            let (up, turn) = (self.rand(), self.rand() - 0.5);
            let q = &mut self.all[i];
            q.v[1] -= hard.min(1600.0) * 0.7 * up;
            q.w += turn * 9.0;
        }
    }

    fn pair(&self, i: usize, j: usize, h: f32, hits: &mut Vec<Hit>) {
        let k = self.k;
        let (a, b) = (&self.all[i], &self.all[j]);
        let d = [b.x - a.x, b.y - a.y];
        if a.out != b.out || b.gone || dot(d, d) > 8.0 * k * k {
            return;
        }
        // the side they overlap the least on is the one they touch with
        let mut best = (f32::MAX, [0.0; 2]);
        for (q, turn) in [(a, b.a - a.a), (b, a.a - b.a)] {
            let (s, c) = q.a.sin_cos();
            let reach = k * (1.0 + turn.sin().abs() + turn.cos().abs());
            for n in [[c, s], [-s, c]] {
                let l = dot(d, n);
                let deep = reach - l.abs();
                if deep <= 0.0 {
                    return;
                }
                if deep < best.0 - 0.01 {
                    best = (deep, if l < 0.0 { [-n[0], -n[1]] } else { n });
                }
            }
        }
        let (deep, n) = best;
        let inside = |p: [f32; 2], q: &Body| {
            let (s, c) = q.a.sin_cos();
            let r = [p[0] - q.x, p[1] - q.y];
            (r[0] * c + r[1] * s).abs() < k + 0.3 && (r[1] * c - r[0] * s).abs() < k + 0.3
        };
        let mut add = |p: [f32; 2]| {
            let (ra, rb) = ([p[0] - a.x, p[1] - a.y], [p[0] - b.x, p[1] - b.y]);
            let v = [b.v[0] - b.w * rb[1] - a.v[0] + a.w * ra[1], b.v[1] + b.w * rb[0] - a.v[1] - a.w * ra[0]];
            hits.push(Hit { a: Some(i), b: j, p, n, want: want(dot(v, n), deep, h), jn: 0.0, jt: 0.0 });
        };
        let mut any = false;
        for (from, on) in [(b, a), (a, b)] {
            for p in corners(from, k).into_iter().filter(|p| inside(*p, on)) {
                add(p);
                any = true;
            }
        }
        if !any {
            add([(a.x + b.x) / 2.0, (a.y + b.y) / 2.0]);
        }
    }
}

// how fast they should part: bouncing off, or just enough to not sink into each other
fn want(v: f32, deep: f32, h: f32) -> f32 {
    let out = ((deep - 0.4).max(0.0) * 0.18 / h).min(260.0);
    out.max(if v < -90.0 { -v * BOUNCE } else { 0.0 })
}
