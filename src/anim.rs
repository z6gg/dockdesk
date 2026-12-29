// a value that glides to its goal
#[derive(Clone, Copy, Default, Debug)]
pub struct Sp {
    pub x: f32,
    pub v: f32,
    pub to: f32,
}

impl Sp {
    pub fn at(x: f32) -> Self {
        Self { x, v: 0.0, to: x }
    }
    pub fn set(&mut self, x: f32) {
        *self = Self::at(x);
    }
    pub fn rest(&self) -> bool {
        self.x == self.to && self.v == 0.0
    }
    // critically damped, exact for any dt; true while it moves
    pub fn step(&mut self, dt: f32, w: f32) -> bool {
        if self.rest() {
            return false;
        }
        let d = self.x - self.to;
        let t = (self.v + w * d) * dt;
        let e = (-w * dt).exp();
        self.x = self.to + (d + t) * e;
        self.v = (self.v - w * t) * e;
        self.land()
    }
    // the same with an overshoot, z under 1
    pub fn bounce(&mut self, dt: f32, w: f32, z: f32) -> bool {
        if self.rest() {
            return false;
        }
        let n = (dt / 0.002).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as usize {
            self.v += (-w * w * (self.x - self.to) - 2.0 * z * w * self.v) * h;
            self.x += self.v * h;
        }
        self.land()
    }
    fn land(&mut self) -> bool {
        // values run from 0..1 up to pixels, so the threshold follows the goal's size
        let e = if self.to.abs() > 4.0 || self.x.abs() > 4.0 { 0.04 } else { 0.0015 };
        if (self.x - self.to).abs() < e && self.v.abs() < e * 12.0 {
            self.set(self.to);
        }
        !self.rest()
    }
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
