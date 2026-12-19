//! The paper wrap, the stem bundle and the ribbon.
//!
//! The wrap's shape is defined once here (`profile`, `room`) and used both to draw the paper
//! and to keep everything else inside it: stems are routed through it, and flowers, leaves
//! and fillers check `clearance` so nothing pokes through the paper.

use crate::math::*;
use crate::mesh::*;
use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

pub const FRONT: f32 = PI / 2.0; // +Z, where the bow sits
const GAP: f32 = 0.75; // half-angle of the outer sheet's front opening
const TISSUE_SCALE: f32 = 0.9;
const STEM_SPACING: f32 = 0.019;

pub struct Wrap {
    pub tie_y: f32,
    /// Radius of the gathered paper at the tie.
    pub tie_r: f32,
    /// Bottom edge of the paper sleeve below the tie.
    pub sleeve_y: f32,
    /// Where all the stems are cut.
    pub cut_y: f32,
    ref_h: f32,
    ref_r: f32,
    tissue_top: f32,
    tissue_raise: f32,
    outer_top: f32,
    outer_raise: f32,
    next_slot: usize,
}

fn angle_diff(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    if d > PI { d - TAU } else { d }
}

impl Wrap {
    /// `stems`: how many stems will pass through the tie (sizes the bundle).
    pub fn new(c: V3, rd: f32, tie_y: f32, stems: usize) -> Wrap {
        let bundle_r = STEM_SPACING * (stems as f32).sqrt();
        let tie_r = (bundle_r * 1.12 + 0.03).max(0.1);
        Wrap {
            tie_y,
            tie_r,
            sleeve_y: tie_y - 0.3,
            cut_y: tie_y - 0.82,
            ref_h: c.y + rd * 0.05 - tie_y,
            ref_r: rd * 1.17,
            tissue_top: c.y + rd * 0.12,
            tissue_raise: rd * 0.2,
            outer_top: c.y + rd * 0.2,
            outer_raise: rd * 0.45,
            next_slot: 0,
        }
    }

    /// Paper radius (before pleats) at height y, shared by every sheet.
    pub fn profile(&self, y: f32) -> f32 {
        if y < self.tie_y {
            lerp(self.tie_r, self.tie_r * 1.5, (self.tie_y - y) / (self.tie_y - self.sleeve_y))
        } else {
            self.tie_r + (self.ref_r - self.tie_r) * ((y - self.tie_y) / self.ref_h).max(0.0).powf(1.35)
        }
    }

    fn tissue_top_at(&self, ang: f32) -> f32 {
        self.tissue_top + self.tissue_raise * (0.5 - 0.5 * angle_diff(ang, FRONT).cos())
    }
    fn outer_top_at(&self, ang: f32) -> f32 {
        self.outer_top + self.outer_raise * (0.5 - 0.5 * angle_diff(ang, FRONT).cos())
    }

    /// The largest radial distance a point at p may have without crossing paper
    /// (infinite above the paper's edge or below the sleeve).
    pub fn room(&self, p: V3) -> f32 {
        if p.y < self.sleeve_y {
            return f32::INFINITY;
        }
        let ang = p.z.atan2(p.x);
        let edge = 0.07; // wavy-edge allowance
        if p.y < self.tissue_top_at(ang) + edge {
            return self.profile(p.y) * TISSUE_SCALE * 0.985;
        }
        if angle_diff(ang, FRONT).abs() > GAP && p.y < self.outer_top_at(ang) + edge {
            return self.profile(p.y) * 0.985;
        }
        f32::INFINITY
    }

    /// Positive when p is safely inside (or above) the paper.
    pub fn clearance(&self, p: V3) -> f32 {
        self.room(p) - radial(p)
    }

    /// Next stem position in the bundle at the tie (a sunflower spiral, so stems never overlap).
    pub fn slot(&mut self) -> V3 {
        let k = self.next_slot;
        self.next_slot += 1;
        let r = STEM_SPACING * (k as f32 + 0.5).sqrt();
        let a = k as f32 * 2.399_963;
        v3(r * a.cos(), 0.0, r * a.sin())
    }

    /// Stem path from a head, first diving inward to `inner` (so stems run hidden beneath the
    /// flowers instead of across the surface), then down through the wrap to a neat cut.
    pub fn stem_path(&mut self, rng: &mut Rng, head: V3, inner: V3, radius: f32) -> Vec<V3> {
        let slot = self.slot();
        let bow = v3(rng.range(-1.0, 1.0), 0.0, rng.range(-1.0, 1.0)) * 0.04;
        let mut pts = Vec::with_capacity(40);
        for i in 0..6 {
            let mut p = head.lerp(inner, i as f32 / 6.0);
            if i > 0 {
                // Even the top run must stay inside the paper.
                let room = (self.room(p) - radius - 0.012).max(0.05);
                let r = radial(p);
                if r > room {
                    p = v3(p.x * room / r, p.y, p.z * room / r);
                }
            }
            pts.push(p);
        }
        let start = if inner.y < head.y { inner } else { head };
        let h0 = v3(start.x, 0.0, start.z);
        let up = 20;
        for i in 0..=up {
            let t = i as f32 / up as f32;
            let y = lerp(start.y, self.tie_y, t);
            let mut h = h0.lerp(slot, t * t * (3.0 - 2.0 * t)) + bow * (4.0 * t * (1.0 - t));
            if i > 0 {
                let room = (self.room(v3(h.x, y, h.z)) - radius - 0.012).max(radial(slot));
                let r = radial(h);
                if r > room {
                    h = h * (room / r);
                }
            }
            pts.push(v3(h.x, y, h.z));
        }
        let cut = self.cut_y + rng.range(-0.012, 0.012);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let y = lerp(self.tie_y, cut, t);
            let flare = 1.0 + 0.55 * (self.tie_y - y);
            pts.push(v3(slot.x * flare, y, slot.z * flare));
        }
        let last = *pts.last().unwrap();
        pts.insert(pts.len() - 1, last + V3::Y * 0.004);
        pts
    }

    /// Inner tissue sheet + outer sheet with a front opening.
    pub fn draw(&self, m: &mut Mesh, rng: &mut Rng, outer: V3, tissue: V3) {
        self.sheet(m, rng, 0.0, TAU + 0.35, TISSUE_SCALE, true, 7.0, tissue);
        self.sheet(m, rng, FRONT + GAP, FRONT + TAU - GAP, 1.0, false, 5.0, outer);
    }

    #[allow(clippy::too_many_arguments)]
    fn sheet(&self, m: &mut Mesh, rng: &mut Rng, a0: f32, a1: f32, scale: f32, inner: bool, folds: f32, col: V3) {
        let ph = rng.f() * TAU;
        let ph2 = rng.f() * TAU;
        let amp = rng.range(0.03, 0.06);
        const VT: f32 = 0.2;
        m.grid(96, 30, false, PAPER, |u, v| {
            let ang = lerp(a0, a1, u);
            let (y, w) = if v < VT {
                (lerp(self.sleeve_y, self.tie_y, v / VT), 0.0)
            } else {
                let w = (v - VT) / (1.0 - VT);
                let top = if inner { self.tissue_top_at(ang) } else { self.outer_top_at(ang) };
                (lerp(self.tie_y, top + amp * (ang * 3.0 + ph).sin(), w), w)
            };
            // Pleats only push outward, so `room` (based on the bare profile) stays valid.
            let pleat = 1.0 + 0.07 * w * (ang * folds + ph2).sin().abs();
            let crinkle = 1.0 + 0.012 * w * (1.0 + (ang * 23.0 + v * 17.0 + ph).sin());
            let rr = self.profile(y) * scale * pleat * crinkle * (1.0 + 0.02 * u);
            let p = v3(ang.cos() * rr, y, ang.sin() * rr);
            let shade = 0.8 + 0.2 * w + 0.8 * (pleat - 1.0);
            (p, col * shade)
        });
    }

    pub fn ribbon(&self, m: &mut Mesh, col: V3) {
        let r = self.tie_r + 0.018;
        let ty = self.tie_y;
        m.grid(40, 2, true, SATIN, |u, v| {
            let a = u * TAU;
            (v3(a.cos() * r, ty + (v - 0.5) * 0.07, a.sin() * r), col * (0.9 + 0.1 * v))
        });
        let f = v3(0.0, ty, r + 0.01);
        for s in [-1.0f32, 1.0] {
            let side = V3::X * s;
            let wdir = (V3::Y - side * 0.5).norm();
            m.grid(4, 32, false, SATIN, move |u, v| {
                let a = v * TAU;
                let out = 0.12 * (1.0 - a.cos());
                let path = f + side * out + V3::Y * (0.5 * out) + V3::Z * (0.05 * a.sin());
                let w = 0.055 * (0.35 + 0.65 * (a * 0.5).sin());
                (path + wdir * ((u - 0.5) * w), col * (0.85 + 0.2 * (a * 0.5).sin()))
            });
            m.grid(4, 16, false, SATIN, move |u, v| {
                let path = f + side * (0.015 + 0.09 * v) + V3::Y * (-0.34 * v)
                    + V3::Z * (0.02 + 0.025 * (v * 5.0).sin());
                let th = 0.3 + 0.9 * v;
                let wd = (side * th.cos() + V3::Z * (th.sin() * s)).norm();
                let mut p = path + wd * ((u - 0.5) * 0.05);
                p.y += 0.035 * (1.0 - (2.0 * u - 1.0).abs()) * smoothstep(0.9, 1.0, v);
                (p, col * (0.85 + 0.1 * v))
            });
        }
        let kb = Basis::from_axis(V3::Z);
        m.ellipsoid(f + V3::Z * 0.01, &kb, v3(0.032, 0.03, 0.028), 10, 6, SATIN, |_, _| col * 0.95);
    }
}
