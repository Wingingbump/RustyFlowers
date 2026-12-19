//! Procedural flower heads, foliage and fillers.
//!
//! Every flower is built from one parametric petal surface (`petal`) with different shape
//! settings, plus small extras (calyx, stamens, florets). Each petal also gets a little random
//! twist, lean, edge waviness and tint so no two are identical.

use crate::math::*;
use crate::mesh::*;
use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const GOLDEN: f32 = 2.399_963;

/// Shape description for one petal surface.
#[derive(Clone, Copy)]
pub struct Petal {
    pub len: f32,
    /// Full width at the widest point.
    pub width: f32,
    /// Outline exponents: width ∝ v^a (1-v)^b.  Small b = rounded tip, large a = narrow claw.
    pub a: f32,
    pub b: f32,
    /// Edges lift toward the flower's center.
    pub cup: f32,
    /// 0..1: wrap the petal around the flower axis (tight bud centers).
    pub wrap: f32,
    /// Edges near the tip roll outward (open roses).
    pub roll: f32,
    /// Whole petal bends outward along its length (negative = inward).
    pub curl: f32,
    pub ruffle: f32,
    pub freq: f32,
    pub phase: f32,
    /// Smallest wrap radius; giving each petal its own keeps nested shells from intersecting.
    pub rho_min: f32,
    /// Natural irregularity: twist along the length, sideways lean, wavy edge.
    pub twist: f32,
    pub lean: f32,
    pub edge: f32,
    /// Serrated tip (carnations).
    pub teeth: f32,
    /// Grid resolution (across, along).
    pub res: (usize, usize),
    pub base: V3,
    pub tip: V3,
}

impl Petal {
    pub fn new(len: f32, width: f32, base: V3, tip: V3) -> Petal {
        Petal {
            len,
            width,
            a: 0.5,
            b: 0.4,
            cup: 0.4,
            wrap: 0.0,
            roll: 0.0,
            curl: 0.0,
            ruffle: 0.0,
            freq: 6.0,
            phase: 0.0,
            rho_min: len * 0.12,
            twist: 0.0,
            lean: 0.0,
            edge: 0.0,
            teeth: 0.0,
            res: (12, 14),
            base,
            tip,
        }
    }

    /// Give the petal its own small imperfections (always draws the same number of randoms).
    pub fn organic(mut self, rng: &mut Rng, amount: f32) -> Petal {
        self.twist = rng.range(-0.3, 0.3) * amount;
        self.lean = rng.range(-0.07, 0.07) * amount;
        self.edge = 0.07 * amount;
        self.phase = rng.f() * TAU;
        let tint = rng.range(0.94, 1.04);
        self.base = (self.base * tint).min1();
        self.tip = (self.tip * tint).min1();
        self
    }
}

/// A placed flower head, used for collision checks by leaves and fillers.
#[derive(Clone, Copy)]
pub struct Head {
    pub pos: V3,
    /// Radius of the space the open flower occupies.
    pub reach: f32,
}

/// True if p is inside (a scaled sphere around) any flower head.
pub fn hits_heads(p: V3, heads: &[Head], k: f32) -> bool {
    heads.iter().any(|h| (p - h.pos).len() < h.reach * k)
}

/// Place one petal around a flower: `phi` is its angle around the axis, `tilt` how far it
/// leans away from the axis (0 = closed bud, π/2 = flat open), `r0` its distance from center.
#[allow(clippy::too_many_arguments)]
pub fn petal(m: &mut Mesh, mat: Mat, center: V3, bs: &Basis, phi: f32, tilt: f32, r0: f32, s: &Petal) {
    let radial = bs.u * phi.cos() + bs.v * phi.sin();
    let across = bs.w.cross(radial);
    let (st, ct) = tilt.sin_cos();
    let along = bs.w * ct + radial * st;
    let inward = bs.w * st - radial * ct;
    let maxw = s.a.powf(s.a) * s.b.powf(s.b) / (s.a + s.b).powf(s.a + s.b);
    let s = *s;
    m.grid(s.res.0, s.res.1, false, mat, move |u, v| {
        let sx = u * 2.0 - 1.0;
        let mut hw = 0.5 * s.width * v.powf(s.a) * (1.0 - v).max(0.0).powf(s.b) / maxw;
        hw *= 1.0 + s.edge * v * ((v * 17.0 + s.phase * 3.0).sin() * 0.6 + (v * 29.0 + s.phase * 7.0).sin() * 0.4);
        let x = sx * hw;
        let mut y = v * s.len;
        if s.teeth > 0.0 {
            y *= 1.0 - s.teeth * (sx * PI * 3.5 + s.phase).sin().abs() * smoothstep(0.55, 1.0, v);
        }
        let mut z = sx * sx * hw * (s.cup - s.roll * v * v);
        let mut xx = x;
        if s.wrap > 0.0 {
            let rho = (r0 + y * st).max(s.rho_min);
            let ang = (x / rho).clamp(-2.5, 2.5);
            xx = lerp(x, rho * ang.sin(), s.wrap);
            z = lerp(z, rho * (1.0 - ang.cos()), s.wrap);
        }
        xx += s.lean * s.len * v * v;
        z -= s.curl * s.len * v * v;
        z += s.ruffle * hw * (sx * s.freq + s.phase).sin() * v * v;
        let (ts, tc) = (s.twist * v).sin_cos();
        let (xr, zr) = (xx * tc - z * ts, xx * ts + z * tc);
        let p = center + radial * r0 + along * y + across * xr + inward * zr;
        (p, s.base.lerp(s.tip, v.powf(0.7)))
    });
}

fn calyx(m: &mut Mesh, c: V3, bs: &Basis, size: f32, rng: &mut Rng) {
    let green = hex(0x5f8a3f);
    m.ellipsoid(c - bs.w * (size * 0.05), bs, v3(0.12, 0.12, 0.1) * size, 10, 6, STEM, |_, v| {
        green * (0.8 + 0.25 * v)
    });
    let phase = rng.f() * TAU;
    for k in 0..5 {
        let mut p = Petal::new(size * 0.5, size * 0.13, hex(0x4e7a35), hex(0x7aa156)).organic(rng, 1.0);
        p.a = 0.3;
        p.b = 0.9;
        p.cup = 0.2;
        p.curl = 0.25;
        p.res = (4, 8);
        let tilt = 1.9 + rng.range(-0.2, 0.25);
        petal(m, LEAF, c - bs.w * (size * 0.08), bs, phase + k as f32 * TAU / 5.0, tilt, size * 0.06, &p);
    }
}

/// Richer, slightly darker version of a color for petal bases. Boosting saturation (rather
/// than squaring) keeps pale flowers pink/peach instead of turning them grey-brown.
fn deepen(col: V3, k: f32) -> V3 {
    let lum = col.dot(v3(0.3, 0.59, 0.11));
    let sat = V3::ONE * lum + (col - V3::ONE * lum) * 1.6;
    (v3(sat.x.max(0.0), sat.y.max(0.0), sat.z.max(0.0)) * (k + 0.1)).min1()
}

pub fn rose(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32, peony: bool) {
    let bs = Basis::from_axis(axis);
    let n = if peony { 34 + rng.int(8) } else { 20 + rng.int(6) };
    let deep = deepen(col, 0.8);
    let tip = col.lerp(V3::ONE, 0.12);
    let phase = rng.f() * TAU;
    for k in 0..n {
        let t = k as f32 / (n - 1) as f32; // 0 = innermost, 1 = outermost
        let jitter = rng.range(-0.12, 0.12);
        let jt = rng.range(-0.07, 0.07);
        let (len, tilt) = if peony {
            (
                size * (0.55 + 0.45 * t.powf(0.5)),
                (0.18 + 1.0 * t.powf(1.2)) * (0.35 + 0.65 * open) + jt,
            )
        } else {
            (
                size * (0.42 + 0.58 * t.powf(0.6)),
                (0.06 + 1.15 * t.powf(1.5)) * (0.3 + 0.7 * open) + jt,
            )
        };
        let mut p = Petal::new(len, len * (0.95 + 0.25 * t), deep.lerp(col, 0.3 + 0.4 * t), tip)
            .organic(rng, 0.4 + 0.6 * t);
        p.a = 0.55;
        p.b = 0.32;
        if peony {
            p.wrap = (1.0 - t).powf(2.0) * 0.6;
            p.cup = 0.8;
            p.roll = 0.3 * t * t * open;
            p.curl = 0.05 * t * open;
            p.ruffle = 0.18;
            p.freq = 9.0;
            p.rho_min = size * (0.06 + 0.3 * t);
        } else {
            p.wrap = (1.0 - t).powf(1.3) * (1.0 - 0.35 * open);
            p.cup = lerp(0.9, 0.45, t);
            p.roll = 0.9 * t * t * open;
            p.curl = 0.12 * t * open;
            p.ruffle = 0.05;
            p.freq = 4.0;
            p.rho_min = size * (0.04 + 0.22 * t);
        }
        let r0 = size * (0.015 + 0.1 * t);
        petal(m, PETAL, c, &bs, phase + k as f32 * GOLDEN + jitter, tilt, r0, &p);
    }
    calyx(m, c, &bs, size, rng);
}

/// Ranunculus: dozens of small, very round petals in tight concentric cups around a green eye.
pub fn ranunculus(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let n = 46 + rng.int(10);
    let deep = deepen(col, 0.85);
    let tip = col.lerp(V3::ONE, 0.15);
    let phase = rng.f() * TAU;
    for k in 0..n {
        let t = k as f32 / (n - 1) as f32;
        let jitter = rng.range(-0.1, 0.1);
        let jt = rng.range(-0.05, 0.05);
        let len = size * (0.3 + 0.5 * t.powf(0.8));
        let mut p = Petal::new(len, len * 1.15, deep.lerp(col, 0.4 + 0.4 * t), tip).organic(rng, 0.5);
        p.a = 0.6;
        p.b = 0.22;
        p.cup = lerp(1.2, 0.7, t);
        p.wrap = (1.0 - t) * 0.9;
        p.rho_min = size * (0.06 + 0.32 * t);
        p.curl = 0.05 * t * open;
        p.res = (8, 8);
        let tilt = (0.1 + 0.85 * t.powf(1.4)) * (0.45 + 0.55 * open) + jt;
        petal(m, PETAL, c, &bs, phase + k as f32 * GOLDEN + jitter, tilt, size * (0.02 + 0.12 * t), &p);
    }
    m.ellipsoid(c + bs.w * (size * 0.1), &bs, v3(0.07, 0.07, 0.05) * size, 10, 6, CENTER, |_, _| hex(0x4a5e24));
    calyx(m, c, &bs, size * 0.8, rng);
}

/// Carnation: crowded fan-shaped petals with frilly, serrated tips; sometimes edged in a second color.
pub fn carnation(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let n = 30 + rng.int(8);
    let picotee = rng.chance(0.35);
    let edge_col = if picotee {
        if col.x + col.y + col.z > 2.2 { hex(0xc2185b) } else { V3::ONE * 0.97 }
    } else {
        col.lerp(V3::ONE, 0.1)
    };
    let deep = deepen(col, 0.85);
    let phase = rng.f() * TAU;
    for k in 0..n {
        let t = k as f32 / (n - 1) as f32;
        let jitter = rng.range(-0.15, 0.15);
        let jt = rng.range(-0.08, 0.08);
        let len = size * (0.5 + 0.5 * t.powf(0.7));
        let tip = col.lerp(edge_col, if picotee { 0.85 } else { 0.5 });
        let mut p = Petal::new(len, len * 1.1, deep.lerp(col, 0.5), tip).organic(rng, 0.6);
        p.a = 1.0;
        p.b = 0.2;
        p.cup = 0.35;
        // The frill must stay well below the mesh resolution across the petal, or it aliases
        // into jagged shards: ~5 waves over 24 columns.
        p.ruffle = 0.28;
        p.freq = 10.0;
        p.teeth = 0.07;
        p.curl = 0.1 * t * open;
        p.res = (24, 10);
        let tilt = (0.25 + 1.0 * t.powf(1.2)) * (0.4 + 0.6 * open) + jt;
        petal(m, PETAL, c, &bs, phase + k as f32 * GOLDEN + jitter, tilt, size * (0.03 + 0.06 * t), &p);
    }
    // Carnations have a long tubular calyx.
    let g = hex(0x6d8f55);
    m.ellipsoid(c - bs.w * (size * 0.18), &bs, v3(0.13, 0.13, 0.3) * size, 12, 8, STEM, |_, v| g * (0.85 + 0.2 * v));
}

/// Lily: six long pointed tepals that recurve as they open, often speckled, with stamens.
pub fn lily(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let phase = rng.f() * TAU;
    let spotted = rng.chance(0.6);
    let throat = col.lerp(hex(0xf2f0c0), 0.55);
    let mat = if spotted { SPOTTED } else { PETAL };
    for k in 0..6 {
        let outer = k % 2 == 0;
        let jt = rng.range(-0.06, 0.06);
        let len = size * if outer { 1.2 } else { 1.15 };
        let width = len * if outer { 0.3 } else { 0.42 };
        let mut p = Petal::new(len, width, throat, col).organic(rng, 1.0);
        p.a = 0.5;
        p.b = 0.8;
        p.cup = 0.5;
        p.curl = 0.05 + 0.45 * open;
        p.ruffle = if outer { 0.0 } else { 0.08 };
        p.freq = 3.0;
        p.res = (8, 16);
        let tilt = 0.25 + 0.75 * open + if outer { 0.05 } else { 0.0 } + jt;
        petal(m, mat, c, &bs, phase + k as f32 * PI / 3.0, tilt, size * 0.05, &p);
    }
    // Stamens with rust-colored anthers, and a central pistil.
    let fil = hex(0xcfe0a0);
    for k in 0..6 {
        let a = phase + (k as f32 + 0.5) * PI / 3.0 + rng.range(-0.1, 0.1);
        let out = bs.u * a.cos() + bs.v * a.sin();
        let dir = (bs.w * 0.9 + out * (0.25 + 0.2 * open)).norm();
        let l = size * rng.range(0.65, 0.8);
        let tip = c + dir * l;
        let mid = c + dir * (l * 0.5) + out * (size * 0.04);
        m.tube(&[c, mid, tip], 4, STEM, |_| size * 0.012, |_| fil);
        let ab = Basis::from_axis(out.cross(bs.w));
        m.ellipsoid(tip, &ab, v3(0.025, 0.025, 0.07) * size, 6, 4, FUZZ, |_, _| hex(0x8a3b12));
    }
    let pis = c + bs.w * (size * 0.85);
    m.tube(&[c, c + bs.w * (size * 0.45), pis], 5, STEM, |_| size * 0.016, |_| hex(0xb9cf86));
    m.ball(pis, size * 0.035, hex(0x9fb86a), FUZZ);
    calyx(m, c, &bs, size * 0.6, rng);
}

/// Hydrangea: a dome of small four-petaled florets.
pub fn hydrangea(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let n = 44 + rng.int(12);
    let r = size * 0.85;
    let green = hex(0xc9dcb0);
    let pale = col.lerp(V3::ONE, 0.35);
    for i in 0..n {
        let k = (i as f32 + 0.5) / n as f32;
        let th = (1.0 - k * (1.0 - 1.35f32.cos())).acos() + rng.range(-0.04, 0.04);
        let az = i as f32 * GOLDEN + rng.range(-0.1, 0.1);
        let d = bs.u * (th.sin() * az.cos()) + bs.v * (th.sin() * az.sin()) + bs.w * th.cos();
        let fpos = c - bs.w * (r * 0.35) + d * r;
        let fs = size * 0.19 * rng.range(0.85, 1.1);
        let fcol = col.lerp(if rng.chance(0.3) { green } else { pale }, rng.range(0.0, 0.35));
        let fb = Basis::from_axis(d);
        let rot = rng.f() * TAU;
        for j in 0..4 {
            let mut p = Petal::new(fs, fs * 0.95, fcol * 0.92, fcol).organic(rng, 0.6);
            p.a = 0.4;
            p.b = 0.3;
            p.cup = 0.15;
            p.res = (5, 5);
            let tilt = lerp(0.5, 1.3, open) + rng.range(-0.1, 0.1);
            petal(m, PETAL, fpos, &fb, rot + j as f32 * PI / 2.0, tilt, fs * 0.05, &p);
        }
        m.ball(fpos + d * (fs * 0.08), fs * 0.12, fcol * 0.65, FUZZ);
    }
}

pub fn tulip(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let phase = rng.f() * TAU;
    let heart = col.lerp(v3(0.98, 0.88, 0.5), 0.45);
    let tip = col.lerp(col * col, 0.25);
    for k in 0..6 {
        let outer = k % 2 == 0;
        let jt = rng.range(-0.04, 0.04);
        let len = size * if outer { 1.3 } else { 1.22 };
        // Tulips stay a smooth cup: petals wrap the axis and only flare slightly as they open.
        let mut p = Petal::new(len, len * 0.78, heart, tip).organic(rng, 0.3);
        p.a = 0.75;
        p.b = 0.45;
        p.cup = 1.2;
        p.wrap = 0.6 - 0.2 * open;
        p.curl = -0.05 + 0.1 * open;
        p.ruffle = 0.0;
        p.res = (12, 16);
        // Outer petals sit on a wider shell than inner ones, so the two layers don't intersect.
        p.rho_min = size * if outer { 0.24 } else { 0.16 };
        let tilt = 0.06 + 0.22 * open + if outer { 0.06 } else { 0.0 } + jt;
        let r0 = size * if outer { 0.07 } else { 0.02 };
        petal(m, PETAL, c, &bs, phase + k as f32 * PI / 3.0, tilt, r0, &p);
    }
    m.ellipsoid(c - bs.w * (size * 0.04), &bs, v3(0.14, 0.14, 0.12) * size, 10, 6, STEM, |_, _| {
        hex(0x6b8f47)
    });
}

fn hash2(a: f32, b: f32) -> f32 {
    let s = (a * 127.1 + b * 311.7).sin() * 43758.547;
    s - s.floor()
}

pub fn daisy(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let phase = rng.f() * TAU;
    let rad = size * 0.24;
    let per = 12 + rng.int(5);
    let pale = col.x + col.y + col.z > 2.5;
    for ring in 0..2 {
        let rf = ring as f32;
        for k in 0..per {
            let jit = rng.range(-0.08, 0.08);
            let jt = rng.range(-0.08, 0.08);
            let lj = rng.range(0.9, 1.05);
            let len = size * 0.95 * lj * (1.0 - 0.08 * rf);
            let mut p = Petal::new(len, size * 0.2, col * 0.86, col.lerp(V3::ONE, 0.1)).organic(rng, 0.8);
            p.a = 0.25;
            p.b = 0.35;
            p.cup = 0.35;
            p.curl = 0.15 * open;
            p.teeth = 0.04;
            p.res = (6, 12);
            let tilt = lerp(0.3, 1.42 - 0.18 * rf, open) + jt;
            let phi = phase + (k as f32 + 0.5 * rf) / per as f32 * TAU + jit;
            petal(m, PETAL, c - bs.w * (size * 0.02), &bs, phi, tilt, rad * (0.75 - 0.08 * rf), &p);
        }
    }
    let (inner, outer) = if pale {
        (hex(0xc9b020), hex(0xf4b80c))
    } else {
        (hex(0x3a2a12), hex(0x7a4a14))
    };
    let h = size * 0.1;
    let bsc = bs;
    m.grid(24, 8, true, CENTER, move |u, v| {
        let a = u * TAU;
        let dir = bsc.u * a.cos() + bsc.v * a.sin();
        let p = c + dir * (v * rad) + bsc.w * (h * (1.0 - v * v));
        let n = 0.8 + 0.35 * hash2(u * 9.0, v * 7.0);
        (p, inner.lerp(outer, v) * n)
    });
    calyx(m, c - bs.w * (size * 0.02), &bs, size * 0.7, rng);
}

pub fn anemone(m: &mut Mesh, rng: &mut Rng, c: V3, axis: V3, size: f32, col: V3, open: f32) {
    let bs = Basis::from_axis(axis);
    let phase = rng.f() * TAU;
    for (ring, count) in [(0, 6), (1, 5)] {
        let rf = ring as f32;
        for k in 0..count {
            let jt = rng.range(-0.06, 0.06);
            let len = size * (0.85 - 0.1 * rf);
            let mut p = Petal::new(len, len * 0.85, col * 0.88, col.lerp(V3::ONE, 0.08)).organic(rng, 1.0);
            p.a = 0.45;
            p.b = 0.3;
            p.cup = 0.45;
            p.curl = 0.06 * open;
            p.ruffle = 0.07;
            p.freq = 5.0;
            let tilt = lerp(0.35, 1.2 - 0.15 * rf, open) + jt;
            let phi = phase + (k as f32 + 0.5 * rf) / count as f32 * TAU;
            petal(m, PETAL, c, &bs, phi, tilt, size * (0.08 - 0.02 * rf), &p);
        }
    }
    let dark = hex(0x1f1a2b);
    m.ellipsoid(c + bs.w * (size * 0.04), &bs, v3(0.15, 0.15, 0.09) * size, 16, 8, CENTER, |_, _| dark);
    for k in 0..18 {
        let a = phase + k as f32 / 18.0 * TAU;
        let p = c + (bs.u * a.cos() + bs.v * a.sin()) * (size * 0.22) + bs.w * (size * 0.06);
        m.ball(p, size * 0.028, hex(0x2a2335), FUZZ);
    }
    calyx(m, c, &bs, size * 0.6, rng);
}

/// A leaf blade. `skew` moves the widest point, `round` < 1 rounds the outline.
#[allow(clippy::too_many_arguments)]
pub fn leaf(m: &mut Mesh, base: V3, dir: V3, normal_hint: V3, len: f32, width: f32, fold: f32, droop: f32, skew: f32, round: f32, col: V3, res: (usize, usize)) {
    let d = dir.norm();
    let side = d.cross(normal_hint).norm();
    let nrm = side.cross(d);
    let tipc = col * 0.85;
    let rib = col.lerp(v3(0.85, 0.92, 0.7), 0.35);
    m.grid(res.0, res.1, false, LEAF, move |u, v| {
        let s = u * 2.0 - 1.0;
        let hw = 0.5 * width * (PI * v.powf(skew)).sin().max(0.0).powf(round);
        let p = base + d * (v * len) + side * (s * hw) + nrm * (fold * s.abs() * hw - droop * v * v * len);
        let c = col.lerp(tipc, v).lerp(rib, (-s.abs() * 14.0).exp() * 0.6);
        (p, c)
    });
}

/// Points along a leaf's blade (center line and edges) for collision checks.
pub fn leaf_probe(base: V3, dir: V3, normal_hint: V3, len: f32, width: f32) -> [V3; 7] {
    let d = dir.norm();
    let side = d.cross(normal_hint).norm() * (width * 0.5);
    let at = |t: f32| base + d * (len * t);
    [at(0.35), at(0.6), at(0.8), at(1.0), at(0.45) + side, at(0.45) - side, at(0.7) + side]
}

/// Florist's greenery: a short stem with alternating small oval leaves. Leaves that would
/// collide (per `ok`) are left off.
pub fn sprig(m: &mut Mesh, rng: &mut Rng, base: V3, dir: V3, len: f32, col: V3, ok: impl Fn(V3) -> bool) -> bool {
    let bend = rng.unit() * (len * 0.15);
    let end = base + dir * len + bend;
    let pts: Vec<V3> = (0..=6).map(|i| {
        let t = i as f32 / 6.0;
        base.lerp(end, t) + bend * (t * (1.0 - t))
    }).collect();
    // A sprig that would pierce a flower or the paper is left out entirely.
    if !pts.iter().skip(1).all(|p| ok(*p)) {
        return false;
    }
    m.tube(&pts, 4, STEM, |v| 0.0045 * (1.0 - 0.5 * v), |_| hex(0x5b6e3c));
    let phase = rng.f() * TAU;
    for i in 2..=6 {
        let p = pts[i];
        let t = (pts[i] - pts[i - 1]).norm();
        let bs = Basis::from_axis(t);
        let a = phase + i as f32 * 2.4;
        let out = bs.u * a.cos() + bs.v * a.sin();
        let l = rng.range(0.055, 0.09) * (1.15 - 0.25 * i as f32 / 6.0);
        let d = if i == 6 { t } else { (out + t * 0.6).norm() };
        let c = col * rng.range(0.85, 1.12);
        let hint = out.cross(t);
        if leaf_probe(p, d, hint, l, l * 0.55).iter().all(|q| ok(*q)) {
            leaf(m, p, d, hint, l, l * 0.55, 0.15, 0.02, 0.8, 0.75, c, (4, 6));
        }
    }
    true
}

/// Draw a stem along a path from `Wrap::stem_path`; the last segment is a tiny closed cut face.
pub fn stem(m: &mut Mesh, pts: &[V3], radius: f32, col: V3) {
    let cut = col.lerp(v3(0.82, 0.9, 0.62), 0.55);
    let n = pts.len() as f32 - 1.0;
    m.tube(
        pts,
        8,
        STEM,
        |v| if v > 0.999 { 0.0 } else { radius * (0.85 + 0.15 * v) },
        |v| if v > 1.0 - 1.5 / n { cut } else { col * (0.92 + 0.12 * v) },
    );
}

pub fn babys_breath(m: &mut Mesh, rng: &mut Rng, tip: V3, dir: V3, path: &[V3], ok: impl Fn(V3) -> bool) {
    let stalk = hex(0x7d9365);
    stem(m, path, 0.007, stalk);
    let n = 5 + rng.int(4);
    for _ in 0..n {
        let d = (dir + rng.unit() * 0.9).norm();
        let l = rng.range(0.06, 0.16);
        let end = tip + d * l;
        let mid = tip.lerp(end, 0.5) + rng.unit() * 0.01;
        let k = 4 + rng.int(5);
        let branch_ok = ok(mid) && ok(end);
        if branch_ok {
            m.tube(&[tip, mid, end], 4, STEM, |_| 0.0035, |_| stalk);
        }
        for _ in 0..k {
            let p = end + rng.unit() * rng.range(0.0, 0.045);
            let w = rng.range(0.9, 1.0);
            let r = rng.range(0.014, 0.022);
            if branch_ok && ok(p) {
                m.ball(p, r, v3(w, w, w * 0.96), FUZZ);
            }
        }
    }
}

pub fn lavender(m: &mut Mesh, rng: &mut Rng, tip: V3, dir: V3, path: &[V3], ok: impl Fn(V3) -> bool) {
    let stalk = hex(0x6f8a5a);
    stem(m, path, 0.008, stalk);
    let len = rng.range(0.26, 0.36);
    let dir = dir.norm();
    let end = tip + dir * len;
    m.tube(&[tip, tip.lerp(end, 0.5), end], 4, STEM, |v| 0.006 * (1.0 - v * 0.6), |_| stalk);
    let bs = Basis::from_axis(dir);
    let (lo, hi) = (hex(0x5d4592), hex(0xa48bd8));
    for i in 0..14 {
        let t = i as f32 / 13.0;
        let pos = tip + dir * (len * t);
        let sc = 1.0 - 0.4 * t;
        for j in 0..5 {
            let a = i as f32 * 0.9 + j as f32 * TAU / 5.0;
            let out = bs.u * a.cos() + bs.v * a.sin();
            let fb = Basis::from_axis((out + dir * 0.8).norm());
            let col = lo.lerp(hi, t) * rng.range(0.88, 1.08);
            let fp = pos + out * (0.016 * sc);
            if ok(fp) {
                m.ellipsoid(fp, &fb, v3(0.011, 0.011, 0.021) * sc, 6, 4, FUZZ, |_, _| col);
            }
        }
    }
}

/// Eucalyptus: round paired leaves along the upper stalk. Leaves that would pass through
/// the paper or a flower head are left off, which also looks natural.
pub fn eucalyptus(m: &mut Mesh, rng: &mut Rng, pts: &[V3], ok: impl Fn(V3) -> bool) {
    let stalk = hex(0x7b6a55);
    stem(m, pts, 0.007, stalk);
    let base_col = hex(0x8fa89a);
    let phase = rng.f() * TAU;
    for j in 1..11 {
        let t = (pts[j + 1] - pts[j - 1]).norm(); // points down the stalk
        let bs = Basis::from_axis(t);
        let a = phase + j as f32 * PI / 2.0;
        let out = bs.u * a.cos() + bs.v * a.sin();
        let size = 0.06 + 0.006 * j as f32;
        for side in [1.0f32, -1.0] {
            let d = (out * side - t * 0.35).norm();
            let col = base_col * rng.range(0.9, 1.08);
            let hint = out.cross(t);
            if ok(pts[j]) && leaf_probe(pts[j], d, hint, size, size * 0.95).iter().all(|q| ok(*q)) {
                leaf(m, pts[j], d, hint, size, size * 0.95, 0.05, 0.0, 1.0, 0.55, col, (5, 7));
            }
        }
    }
}
