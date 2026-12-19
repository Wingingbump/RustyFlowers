//! Interleaved triangle mesh + parametric surface builders.
//!
//! Vertex layout (15 floats):
//! position(3) normal(3) color(3) sway translucency specular kind u v
//! `kind` selects a procedural surface pattern in the fragment shader; (u, v) are the
//! surface's own parameters (across/along a petal, around/along a tube...).

use crate::math::*;
use std::f32::consts::{PI, TAU};

pub const STRIDE: usize = 15;

/// Per-surface material knobs passed through to the shader.
#[derive(Clone, Copy)]
pub struct Mat {
    /// 1 = moves in the breeze, 0 = static (paper, ribbon).
    pub sway: f32,
    /// How much light bleeds through from behind.
    pub trans: f32,
    pub spec: f32,
    /// Shader pattern: 0 plain, 1 petal, 2 leaf, 3 paper, 4 satin, 5 stem, 6 flower center,
    /// 7 speckled petal (lilies).
    pub kind: f32,
}

pub const PETAL: Mat = Mat { sway: 1.0, trans: 0.65, spec: 0.12, kind: 1.0 };
pub const SPOTTED: Mat = Mat { sway: 1.0, trans: 0.6, spec: 0.15, kind: 7.0 };
pub const LEAF: Mat = Mat { sway: 1.0, trans: 0.3, spec: 0.45, kind: 2.0 };
pub const STEM: Mat = Mat { sway: 1.0, trans: 0.1, spec: 0.3, kind: 5.0 };
pub const FUZZ: Mat = Mat { sway: 1.0, trans: 0.25, spec: 0.0, kind: 0.0 };
pub const CENTER: Mat = Mat { sway: 1.0, trans: 0.2, spec: 0.05, kind: 6.0 };
pub const PAPER: Mat = Mat { sway: 0.0, trans: 0.3, spec: 0.03, kind: 3.0 };
pub const SATIN: Mat = Mat { sway: 0.0, trans: 0.05, spec: 0.9, kind: 4.0 };

#[derive(Default)]
pub struct Mesh {
    pub verts: Vec<f32>,
    pub idx: Vec<u32>,
}

impl Mesh {
    pub fn clear(&mut self) {
        self.verts.clear();
        self.idx.clear();
    }

    pub fn vcount(&self) -> u32 {
        (self.verts.len() / STRIDE) as u32
    }

    /// Build a (nu × nv) quad grid from a surface function f(u, v) -> (position, color).
    /// Normals are accumulated from faces; winding matches cross(dP/du, dP/dv) so the
    /// shader can flip normals on back faces consistently.
    pub fn grid(
        &mut self,
        nu: usize,
        nv: usize,
        wrap_u: bool,
        mat: Mat,
        f: impl Fn(f32, f32) -> (V3, V3),
    ) {
        let cols = if wrap_u { nu } else { nu + 1 };
        let rows = nv + 1;
        let mut ps = Vec::with_capacity(cols * rows);
        let mut cs = Vec::with_capacity(cols * rows);
        let mut uvs = Vec::with_capacity(cols * rows);
        for j in 0..rows {
            let v = j as f32 / nv as f32;
            for i in 0..cols {
                let u = i as f32 / nu as f32;
                let (p, c) = f(u, v);
                ps.push(p);
                cs.push(c);
                uvs.push((u, v));
            }
        }
        let mut ns = vec![V3::ZERO; ps.len()];
        let base = self.vcount();
        for j in 0..nv {
            for i in 0..nu {
                let i1 = if wrap_u { (i + 1) % nu } else { i + 1 };
                let a = j * cols + i;
                let b = j * cols + i1;
                let c = (j + 1) * cols + i1;
                let d = (j + 1) * cols + i;
                let n1 = (ps[b] - ps[a]).cross(ps[c] - ps[a]);
                let n2 = (ps[c] - ps[a]).cross(ps[d] - ps[a]);
                ns[a] += n1 + n2;
                ns[b] += n1;
                ns[c] += n1 + n2;
                ns[d] += n2;
                for k in [a, b, c, a, c, d] {
                    self.idx.push(base + k as u32);
                }
            }
        }
        self.verts.reserve(ps.len() * STRIDE);
        for k in 0..ps.len() {
            let (p, n, c, (u, v)) = (ps[k], ns[k].norm(), cs[k].min1(), uvs[k]);
            self.verts.extend_from_slice(&[
                p.x, p.y, p.z, n.x, n.y, n.z, c.x, c.y, c.z, mat.sway, mat.trans, mat.spec, mat.kind, u, v,
            ]);
        }
    }

    /// A tube swept along a polyline, using parallel-transport frames so it never twists.
    pub fn tube(
        &mut self,
        pts: &[V3],
        sides: usize,
        mat: Mat,
        radius: impl Fn(f32) -> f32,
        color: impl Fn(f32) -> V3,
    ) {
        let n = pts.len();
        if n < 2 {
            return;
        }
        let tan: Vec<V3> = (0..n)
            .map(|i| (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).norm())
            .collect();
        let r = if tan[0].x.abs() < 0.9 { V3::X } else { V3::Z };
        let mut cur = tan[0].cross(r).norm();
        let mut nor = Vec::with_capacity(n);
        for t in &tan {
            cur = (cur - *t * t.dot(cur)).norm();
            nor.push(cur);
        }
        let bin: Vec<V3> = (0..n).map(|i| tan[i].cross(nor[i])).collect();
        let segs = n - 1;
        self.grid(sides, segs, true, mat, |u, v| {
            let j = ((v * segs as f32).round() as usize).min(segs);
            let a = u * TAU;
            let p = pts[j] + (nor[j] * a.cos() + bin[j] * a.sin()) * radius(v);
            (p, color(v))
        });
    }

    pub fn ellipsoid(
        &mut self,
        c: V3,
        bs: &Basis,
        r: V3,
        nu: usize,
        nv: usize,
        mat: Mat,
        color: impl Fn(f32, f32) -> V3,
    ) {
        let bs = *bs;
        self.grid(nu, nv, true, mat, |u, v| {
            let lon = u * TAU;
            let lat = (v - 0.5) * PI;
            let p = c
                + bs.u * (lat.cos() * lon.cos() * r.x)
                + bs.v * (lat.cos() * lon.sin() * r.y)
                + bs.w * (lat.sin() * r.z);
            (p, color(u, v))
        });
    }

    /// A small low-poly sphere (baby's breath blossoms, stamens).
    pub fn ball(&mut self, c: V3, rad: f32, col: V3, mat: Mat) {
        let bs = Basis::from_axis(V3::Y);
        self.ellipsoid(c, &bs, v3(rad, rad, rad), 6, 4, mat, |_, _| col);
    }

}
