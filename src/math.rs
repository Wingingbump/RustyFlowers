//! Tiny vector / matrix toolkit — no dependencies.

use core::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const ONE: V3 = v3(1.0, 1.0, 1.0);
    pub const X: V3 = v3(1.0, 0.0, 0.0);
    pub const Y: V3 = v3(0.0, 1.0, 0.0);
    pub const Z: V3 = v3(0.0, 0.0, 1.0);

    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    /// Unit vector; falls back to +Y for degenerate input.
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l > 1e-9 { self * (1.0 / l) } else { V3::Y }
    }
    pub fn lerp(self, o: V3, t: f32) -> V3 {
        self + (o - self) * t
    }
    pub fn min1(self) -> V3 {
        v3(self.x.min(1.0), self.y.min(1.0), self.z.min(1.0))
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
}
/// Component-wise product (handy for tinting colors).
impl Mul<V3> for V3 {
    type Output = V3;
    fn mul(self, o: V3) -> V3 {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        v3(-self.x, -self.y, -self.z)
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// sRGB hex color -> 0..1 components.
pub fn hex(h: u32) -> V3 {
    v3(
        ((h >> 16) & 0xff) as f32 / 255.0,
        ((h >> 8) & 0xff) as f32 / 255.0,
        (h & 0xff) as f32 / 255.0,
    )
}

/// Point on the unit sphere from polar angle (from +Y) and azimuth.
pub fn sph(theta: f32, az: f32) -> V3 {
    v3(theta.sin() * az.cos(), theta.cos(), theta.sin() * az.sin())
}

/// Right-handed orthonormal basis (u × v = w) around a main axis `w`.
#[derive(Clone, Copy, Debug)]
pub struct Basis {
    pub u: V3,
    pub v: V3,
    pub w: V3,
}

impl Basis {
    pub fn from_axis(w: V3) -> Basis {
        let w = w.norm();
        let r = if w.y.abs() < 0.95 { V3::Y } else { V3::X };
        let u = r.cross(w).norm();
        let v = w.cross(u);
        Basis { u, v, w }
    }
}

/// Column-major 4x4 matrix, as WebGL expects.
pub type M4 = [f32; 16];

pub fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> M4 {
    let f = 1.0 / (fovy * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (far + near) * nf, -1.0,
        0.0, 0.0, 2.0 * far * near * nf, 0.0,
    ]
}

pub fn look_at(eye: V3, target: V3, up: V3) -> M4 {
    let f = (target - eye).norm();
    let s = f.cross(up).norm();
    let u = s.cross(f);
    [
        s.x, u.x, -f.x, 0.0,
        s.y, u.y, -f.y, 0.0,
        s.z, u.z, -f.z, 0.0,
        -s.dot(eye), -u.dot(eye), f.dot(eye), 1.0,
    ]
}

pub fn ortho(half: f32, near: f32, far: f32) -> M4 {
    let nf = 1.0 / (near - far);
    [
        1.0 / half, 0.0, 0.0, 0.0,
        0.0, 1.0 / half, 0.0, 0.0,
        0.0, 0.0, 2.0 * nf, 0.0,
        0.0, 0.0, (far + near) * nf, 1.0,
    ]
}

/// Horizontal distance from the bouquet's vertical axis.
pub fn radial(p: V3) -> f32 {
    (p.x * p.x + p.z * p.z).sqrt()
}

pub fn mul(a: &M4, b: &M4) -> M4 {
    let mut r = [0.0; 16];
    for c in 0..4 {
        for row in 0..4 {
            r[c * 4 + row] = (0..4).map(|k| a[k * 4 + row] * b[c * 4 + k]).sum();
        }
    }
    r
}
