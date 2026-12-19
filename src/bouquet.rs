//! Arranges flowers into a hand-tied bouquet with paper wrap and a satin bow.

use crate::flowers::{self, GOLDEN, Head, hits_heads, leaf_probe};
use crate::math::*;
use crate::mesh::*;
use crate::rng::Rng;
use crate::wrap::Wrap;
use std::f32::consts::{PI, TAU};

pub struct Params {
    pub seed: u32,
    pub count: u32,
    pub palette: u32,
    pub wrap: u32,
    /// 0 = buds, 1 = fully open. Changing it never changes the random layout.
    pub open: f32,
}

pub struct Info {
    pub name: String,
    pub recipe: String,
    /// [top y, bottom y, horizontal radius, tie y] for camera framing.
    pub frame: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Rose,
    Peony,
    Tulip,
    Daisy,
    Anemone,
    Ranunculus,
    Carnation,
    Lily,
    Hydrangea,
}

const KINDS: [Kind; 9] = [
    Kind::Rose,
    Kind::Peony,
    Kind::Tulip,
    Kind::Daisy,
    Kind::Anemone,
    Kind::Ranunculus,
    Kind::Carnation,
    Kind::Lily,
    Kind::Hydrangea,
];
const KIND_NAMES: [(&str, &str); 9] = [
    ("rose", "roses"),
    ("peony", "peonies"),
    ("tulip", "tulips"),
    ("daisy", "daisies"),
    ("anemone", "anemones"),
    ("ranunculus", "ranunculus"),
    ("carnation", "carnations"),
    ("lily", "lilies"),
    ("hydrangea", "hydrangeas"),
];

impl Kind {
    /// (size range, reach as a multiple of size: how far the open flower spreads).
    fn shape(self) -> ((f32, f32), f32) {
        match self {
            Kind::Rose => ((0.23, 0.276), 1.0),
            Kind::Peony => ((0.276, 0.32), 1.05),
            Kind::Tulip => ((0.18, 0.22), 0.75),
            Kind::Daisy => ((0.2, 0.23), 1.1),
            Kind::Anemone => ((0.22, 0.25), 1.0),
            Kind::Ranunculus => ((0.2, 0.24), 0.9),
            Kind::Carnation => ((0.2, 0.24), 1.0),
            Kind::Lily => ((0.25, 0.29), 1.2),
            Kind::Hydrangea => ((0.28, 0.32), 1.0),
        }
    }
}

struct Palette {
    flowers: &'static [u32],
    /// Weights in KINDS order: rose, peony, tulip, daisy, anemone, ranunculus, carnation, lily, hydrangea.
    kinds: [f32; 9],
    ribbon: u32,
    babys: bool,
    lavender: bool,
    eucalyptus: bool,
}

// Order must match PALETTES in web/main.js.
const PALETTES: [Palette; 6] = [
    // Blush
    Palette { flowers: &[0xf7b8c4, 0xee8fa6, 0xfde4e1, 0xf9c9a8, 0xd9667f], kinds: [3.0, 2.0, 1.0, 0.5, 0.4, 2.0, 1.5, 0.6, 1.2], ribbon: 0xc97b8c, babys: true, lavender: false, eucalyptus: true },
    // Sunset
    Palette { flowers: &[0xff7a45, 0xffb347, 0xffd166, 0xe63946, 0xf4845f], kinds: [2.0, 0.5, 2.0, 1.5, 0.3, 2.0, 1.5, 1.0, 0.3], ribbon: 0x8c3b2a, babys: false, lavender: false, eucalyptus: true },
    // Twilight
    Palette { flowers: &[0xb39ddb, 0x7e57c2, 0xe6dcf5, 0x6d8bd6, 0xf2f0fa], kinds: [1.5, 1.0, 1.0, 0.5, 1.5, 1.0, 0.8, 0.5, 2.0], ribbon: 0x4a3b78, babys: false, lavender: true, eucalyptus: true },
    // Classic
    Palette { flowers: &[0x8f1018, 0xad1620, 0x6a0810, 0x9c0f18], kinds: [4.0, 0.5, 0.5, 0.0, 0.6, 1.0, 1.5, 0.3, 0.2], ribbon: 0x26221f, babys: true, lavender: false, eucalyptus: false },
    // Meadow
    Palette { flowers: &[0xffd23f, 0xffffff, 0x9b5de5, 0xf15bb5, 0x00bbf9, 0xfe9a37], kinds: [0.5, 0.2, 1.0, 3.0, 1.5, 1.0, 0.8, 0.5, 0.5], ribbon: 0x6a8d4f, babys: true, lavender: true, eucalyptus: false },
    // Snow
    Palette { flowers: &[0xfbf8f2, 0xf3ede1, 0xeee6d8, 0xf6f1e9], kinds: [2.0, 2.0, 1.0, 1.0, 1.0, 1.5, 1.0, 1.5, 1.5], ribbon: 0xcdb892, babys: true, lavender: false, eucalyptus: true },
];

struct WrapColors {
    outer: u32,
    tissue: u32,
}

// Order must match WRAPS in web/main.js.
const WRAPS: [WrapColors; 6] = [
    WrapColors { outer: 0xc49a6c, tissue: 0xf3e6d3 }, // Kraft
    WrapColors { outer: 0xf2c6c8, tissue: 0xfff3f1 }, // Blush
    WrapColors { outer: 0xf4efe6, tissue: 0xe6dccb }, // Ivory
    WrapColors { outer: 0xa9b99a, tissue: 0xeef2e6 }, // Sage
    WrapColors { outer: 0x2a2a2e, tissue: 0xd9d4cc }, // Noir
    WrapColors { outer: 0x3d5a80, tissue: 0xe0f4f5 }, // Ocean
];

const ADJ: [&str; 20] = [
    "Velvet", "Golden", "Quiet", "Morning", "Midsummer", "Wild", "Honeyed", "Moonlit", "Gentle", "Sunlit",
    "Painted", "Secret", "Tender", "Lantern", "Silver", "Rambling", "Candlelit", "Faraway", "Hushed", "Sweet",
];
const NOUN: [&str; 20] = [
    "Garden", "Promise", "Meadow", "Reverie", "Serenade", "Hour", "Letter", "Waltz", "Afternoon", "Sonnet",
    "Daydream", "Harbor", "Lullaby", "Postcard", "Orchard", "Parade", "Confession", "Overture", "Keepsake", "Hello",
];

const THETA_MAX: f32 = 1.35; // how far down the sides the flower dome reaches
/// Heads may come this close, as a fraction of their summed reach (petals touch and tuck).
const PACK: f32 = 0.8;

/// Single-variety override (-1 = use the palette's mix).
pub static SOLO: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

fn pick_kind(rng: &mut Rng, w: &[f32; 9]) -> Kind {
    let solo = SOLO.load(std::sync::atomic::Ordering::Relaxed);
    if (0..9).contains(&solo) {
        rng.f();
        return KINDS[solo as usize];
    }
    let total: f32 = w.iter().sum();
    let mut x = rng.f() * total;
    for (i, wi) in w.iter().enumerate() {
        if x < *wi {
            return KINDS[i];
        }
        x -= wi;
    }
    Kind::Rose
}

fn vary(c: V3, rng: &mut Rng) -> V3 {
    let b = rng.range(0.93, 1.04);
    (c * b * v3(rng.range(0.97, 1.02), rng.range(0.97, 1.02), rng.range(0.97, 1.02))).min1()
}

/// Direction on the bouquet dome, polar angle drawn from [t0, t1].
fn cap_dir(rng: &mut Rng, t0: f32, t1: f32) -> V3 {
    sph(rng.range(t0, t1), rng.f() * TAU)
}

/// Everything decided about a flower before it is placed.
struct Plan {
    kind: Kind,
    col: V3,
    size: f32,
    reach: f32,
    depth: f32,
    dir: V3,
    rng: Rng,
}

pub fn build(m: &mut Mesh, p: &Params) -> Info {
    let pal = &PALETTES[p.palette as usize % PALETTES.len()];
    let wcol = &WRAPS[p.wrap as usize % WRAPS.len()];
    let open = p.open.clamp(0.0, 1.0);
    let n = p.count.clamp(3, 40) as usize;
    let mut rng = Rng::new(p.seed as u64);

    // ---- 1. Decide each flower ----
    let rot0 = rng.f() * TAU;
    let mut plans: Vec<Plan> = (0..n)
        .map(|i| {
            let mut r = rng.fork();
            let kind = pick_kind(&mut r, &pal.kinds);
            let mut col = hex(pal.flowers[r.int(pal.flowers.len())]);
            if r.chance(0.45) && matches!(kind, Kind::Daisy | Kind::Anemone | Kind::Lily) {
                col = hex(0xfaf7f0);
            }
            let col = vary(col, &mut r);
            let ((s0, s1), k) = kind.shape();
            let size = r.range(s0, s1);
            // Fibonacci spiral starting position on the dome.
            let t = (i as f32 + 0.5) / n as f32;
            let theta = (1.0 - t * (1.0 - THETA_MAX.cos())).acos() + r.range(-0.05, 0.05);
            let az = rot0 + i as f32 * GOLDEN + r.range(-0.12, 0.12);
            let depth = r.range(0.97, 1.03);
            Plan { kind, col, size, reach: size * k, depth, dir: sph(theta, az), rng: r }
        })
        .collect();

    // ---- 2. Size the dome so the flowers' footprints fill it (a jammed packing covers ~85%) ----
    let area: f32 = plans.iter().map(|q| PI * (PACK * q.reach).powi(2)).sum();
    let rd = (area / (0.86 * TAU * (1.0 - THETA_MAX.cos()))).sqrt().max(0.42);
    let tie_y = -0.6;
    let c = v3(0.0, tie_y + 0.55 + 0.5 * rd, 0.0);

    let n_babys = if pal.babys { 3 + n / 4 } else { 0 };
    let n_lav = if pal.lavender { 3 + n / 6 } else { 0 };
    let n_euc = if pal.eucalyptus { 3 + n / 6 } else { 0 };
    let max_buds = 2 + n / 2;
    let mut wrap = Wrap::new(c, rd, tie_y, n + n_babys + n_lav + n_euc + max_buds);

    // ---- 3. Pack: the tie squeezes the heads together and up, they push back where they touch ----
    // Heads are spheres that may sit a little higher or lower than the dome (small flowers
    // nestle between big ones); the stems hold them near it like springs.
    let cos_max = THETA_MAX.cos();
    let mut pos: Vec<V3> = plans.iter().map(|q| c + q.dir * (rd * q.depth)).collect();
    for it in 0..120 {
        let squeeze = if it < 90 { 0.012 } else { 0.0 };
        for i in 0..n {
            for j in i + 1..n {
                let want = PACK * (plans[i].reach + plans[j].reach);
                let d = pos[j] - pos[i];
                let l = d.len();
                if l < want && l > 1e-6 {
                    // The smaller head gives way more, like a bud pushed aside by a peony.
                    let (ri, rj) = (plans[i].reach, plans[j].reach);
                    let push = d * ((want - l) / l);
                    pos[i] = pos[i] - push * (rj / (ri + rj));
                    pos[j] = pos[j] + push * (ri / (ri + rj));
                }
            }
        }
        for (q, p) in plans.iter_mut().zip(pos.iter_mut()) {
            let off = *p - c;
            let mut dir = off.norm();
            // Squeeze toward the crown (the hand tightening the bunch).
            dir = (dir + (V3::Y - dir * dir.y) * squeeze).norm();
            if dir.y < cos_max {
                let h = v3(dir.x, 0.0, dir.z).norm() * (1.0 - cos_max * cos_max).sqrt();
                dir = h + V3::Y * cos_max;
            }
            // Stem spring: back toward the preferred depth, smaller heads may sink deeper.
            let want = rd * q.depth;
            let lo = want - q.reach * 0.45;
            let rr = (off.len() + (want - off.len()) * 0.15).clamp(lo, want + q.reach * 0.1);
            for _ in 0..12 {
                let at = c + dir * rr;
                let low = at - V3::Y * (q.reach * 0.7);
                if wrap.clearance(at) > q.reach * 0.9 && wrap.clearance(low) > q.reach * 0.55 {
                    break;
                }
                dir = (dir + V3::Y * 0.06).norm();
            }
            q.dir = dir;
            *p = c + dir * rr;
        }
    }

    // ---- 4. Flowers + stems (stems dive inward first, out of sight) ----
    let greens = [hex(0x5d7f3e), hex(0x6b8f47), hex(0x4f7036)];
    let leafy = [hex(0x5d7f3e), hex(0x6b8f47), hex(0x4f7036), hex(0x86a35a), hex(0x3f5f2c)];
    let mut extras: Vec<&str> = Vec::new();
    let mut heads: Vec<Head> = Vec::with_capacity(n);
    let mut counts = [0usize; 9];
    let tie = v3(0.0, tie_y, 0.0);
    for (q, &pos) in plans.iter_mut().zip(pos.iter()) {
        // Heads face along their stem, which fans out from the tie, blended with the dome normal.
        let axis = ((pos - tie).norm() * 0.6 + q.dir * 0.4 + V3::Y * 0.25).norm();
        let r = &mut q.rng;
        let (s, col) = (q.size, q.col);
        match q.kind {
            Kind::Rose => flowers::rose(m, r, pos, axis, s, col, open, false),
            Kind::Peony => flowers::rose(m, r, pos, axis, s, col, open, true),
            Kind::Tulip => flowers::tulip(m, r, pos, axis, s, col, open),
            Kind::Daisy => flowers::daisy(m, r, pos, axis, s, col, open),
            Kind::Anemone => flowers::anemone(m, r, pos, axis, s, col, open),
            Kind::Ranunculus => flowers::ranunculus(m, r, pos, axis, s, col, open),
            Kind::Carnation => flowers::carnation(m, r, pos, axis, s, col, open),
            Kind::Lily => flowers::lily(m, r, pos, axis, s, col, open),
            Kind::Hydrangea => flowers::hydrangea(m, r, pos, axis, s, col, open),
        }
        let g = greens[r.int(3)];
        let base = pos - axis * (s * 0.1);
        let path = wrap.stem_path(r, base, base.lerp(tie, 0.3), 0.014);
        flowers::stem(m, &path, 0.014, g);
        heads.push(Head { pos, reach: q.reach });
        counts[q.kind as usize] += 1;
    }

    // ---- 4b. Fill the holes left between heads: buds first, then leaf clusters ----
    // Sample the dome, find the deepest hole, fill it, repeat until no hole is big enough.
    let bud_col = hex(pal.flowers[0]);
    let mut solids: Vec<Head> = heads.iter().map(|h| Head { pos: h.pos, reach: h.reach }).collect();
    let samples: Vec<V3> = (0..700)
        .map(|i| {
            let t = (i as f32 + 0.5) / 700.0;
            sph((1.0 - t * (1.0 - (THETA_MAX + 0.05).cos())).acos(), i as f32 * GOLDEN)
        })
        .collect();
    let hole = |s: V3, solids: &[Head], wrap: &Wrap| -> f32 {
        let p = c + s * rd;
        if wrap.clearance(p) < 0.06 {
            return 0.0;
        }
        solids.iter().map(|h| (p - h.pos).len() - h.reach * 0.85).fold(f32::INFINITY, f32::min)
    };
    let mut buds = 0;
    let mut gaps = 0;
    for _ in 0..3 * n + 10 {
        let (mut best, mut s) = (0.0, V3::Y);
        for &d in &samples {
            let g = hole(d, &solids, &wrap);
            if g > best {
                best = g;
                s = d;
            }
        }
        if best < 0.035 {
            break;
        }
        let mut r = rng.fork();
        if best > 0.085 && buds < max_buds && r.chance(0.6) {
            // A small bud or spray rose, in the bouquet's main colour.
            let size = (best * 0.95).clamp(0.08, 0.15);
            let pos = c + s * (rd * r.range(0.95, 1.0));
            let axis = ((pos - tie).norm() * 0.5 + s * 0.5 + V3::Y * 0.2).norm();
            let col = vary(bud_col.lerp(hex(pal.flowers[r.int(pal.flowers.len())]), 0.5), &mut r);
            let bloom = open * r.range(0.3, 0.6);
            flowers::rose(m, &mut r, pos, axis, size, col, bloom, false);
            let base = pos - axis * (size * 0.1);
            let path = wrap.stem_path(&mut r, base, base.lerp(tie, 0.3), 0.01);
            flowers::stem(m, &path, 0.01, greens[r.int(3)]);
            heads.push(Head { pos, reach: size * 0.9 });
            solids.push(Head { pos, reach: size * 0.9 });
            buds += 1;
        } else {
            // A cluster of leaves fanning out of the hole from just below the surface.
            let base = c + s * (rd * 0.84);
            let reach = (best * 1.1).clamp(0.05, 0.16);
            let ok = |q: V3| wrap.clearance(q) > 0.02 && !hits_heads(q, &heads, 0.72);
            let k = 3 + r.int(3);
            let a0 = r.f() * TAU;
            let bs = Basis::from_axis(s);
            for j in 0..k {
                let a = a0 + j as f32 * TAU / k as f32 + r.range(-0.3, 0.3);
                let side = bs.u * a.cos() + bs.v * a.sin();
                let out = (s + side * r.range(0.5, 0.9)).norm();
                let len = (reach + rd * 0.16) * r.range(0.8, 1.1);
                let width = len * r.range(0.38, 0.5);
                let col = leafy[r.int(leafy.len())] * r.range(0.85, 1.08);
                let hint = side.cross(out);
                if leaf_probe(base, out, hint, len, width).iter().all(|q| ok(*q)) {
                    flowers::leaf(m, base, out, hint, len, width, 0.25, 0.05, 0.8, 0.85, col, (5, 8));
                }
            }
            solids.push(Head { pos: c + s * rd, reach: reach.max(best * 0.8) });
            gaps += 1;
        }
    }
    let _ = gaps;
    if buds > 0 {
        extras.push("spray roses");
    }

    // ---- 5. Greenery between the heads (instead of a solid filler shape) ----
    {
        let ok = |q: V3| wrap.clearance(q) > 0.02 && !hits_heads(q, &heads, 0.75);
        // A deep bed of foliage that screens the stem column under the flowers.
        for _ in 0..40 + 4 * n {
            let mut r = rng.fork();
            for _ in 0..6 {
                let dir = cap_dir(&mut r, 0.5, 1.9);
                let base = c + dir * (rd * r.range(0.2, 0.45));
                let out = (dir + r.unit() * 0.4 - V3::Y * 0.2).norm();
                let len = r.range(0.2, 0.34);
                let width = len * r.range(0.4, 0.55);
                let hint = (out.cross(V3::Y) + r.unit() * 0.3).norm();
                let col = leafy[r.int(leafy.len())] * r.range(0.8, 1.05);
                if leaf_probe(base, out, hint, len, width).iter().all(|q| ok(*q)) {
                    flowers::leaf(m, base, out, hint, len, width, 0.25, 0.04, 0.8, 0.8, col, (5, 8));
                    break;
                }
            }
        }
        // Leaves fanning out from deep inside.
        for _ in 0..70 + 6 * n {
            let mut r = rng.fork();
            for _ in 0..6 {
                let dir = cap_dir(&mut r, 0.0, 1.75);
                let base = c + dir * (rd * r.range(0.55, 0.75));
                let out = (dir + r.unit() * 0.5).norm();
                let len = r.range(0.14, 0.3);
                let width = len * r.range(0.35, 0.5);
                let hint = r.unit();
                let col = leafy[r.int(leafy.len())] * r.range(0.85, 1.1);
                if leaf_probe(base, out, hint, len, width).iter().all(|q| ok(*q)) {
                    flowers::leaf(m, base, out, hint, len, width, 0.2, 0.06, 0.8, 0.8, col, (5, 8));
                    break;
                }
            }
        }
        // Small-leaved sprigs filling the gaps.
        for _ in 0..40 + 4 * n {
            let mut r = rng.fork();
            for _ in 0..4 {
                let dir = cap_dir(&mut r, 0.0, 1.6);
                let base = c + dir * (rd * r.range(0.4, 0.6));
                let out = (dir + r.unit() * 0.35).norm();
                let len = rd * r.range(0.45, 0.65);
                let col = leafy[r.int(leafy.len())];
                if flowers::sprig(m, &mut r, base, out, len, col, ok) {
                    break;
                }
            }
        }
    }

    // ---- 6. Fillers: placed where they don't collide with heads or paper ----
    for _ in 0..n_babys {
        let mut r = rng.fork();
        let (mut dir, mut tip) = (V3::Y, c);
        for _ in 0..12 {
            dir = cap_dir(&mut r, 0.15, 1.35);
            tip = c + dir * (rd * r.range(1.02, 1.12));
            if !hits_heads(tip, &heads, 1.0) && wrap.clearance(tip) > 0.2 {
                break;
            }
        }
        let path = wrap.stem_path(&mut r, tip, tip.lerp(tie, 0.3), 0.007);
        let (w, hs) = (&wrap, &heads);
        flowers::babys_breath(m, &mut r, tip, dir, &path, |q| w.clearance(q) > 0.03 && !hits_heads(q, hs, 0.95));
    }
    if n_babys > 0 {
        extras.push("baby's breath");
    }
    for _ in 0..n_lav {
        let mut r = rng.fork();
        let (mut spike, mut tip) = (V3::Y, c);
        for _ in 0..12 {
            let dir = cap_dir(&mut r, 0.2, 1.0);
            tip = c + dir * (rd * r.range(0.95, 1.05));
            spike = (dir + V3::Y * 0.5).norm();
            if (0..4).all(|k| !hits_heads(tip + spike * (0.1 * k as f32), &heads, 0.9)) {
                break;
            }
        }
        let path = wrap.stem_path(&mut r, tip, tip.lerp(tie, 0.3), 0.008);
        let hs = &heads;
        flowers::lavender(m, &mut r, tip, spike, &path, |q| !hits_heads(q, hs, 0.9));
    }
    if n_lav > 0 {
        extras.push("lavender");
    }
    for _ in 0..n_euc {
        let mut r = rng.fork();
        let mut tip = c;
        for _ in 0..12 {
            let dir = cap_dir(&mut r, 0.8, 1.3);
            tip = c + dir * (rd * r.range(1.05, 1.18));
            if !hits_heads(tip, &heads, 1.0) && wrap.clearance(tip) > 0.06 {
                break;
            }
        }
        let path = wrap.stem_path(&mut r, tip, tip.lerp(tie, 0.3), 0.007);
        let (w, hs) = (&wrap, &heads);
        flowers::eucalyptus(m, &mut r, &path, |q| w.clearance(q) > 0.015 && !hits_heads(q, hs, 0.9));
    }
    if n_euc > 0 {
        extras.push("eucalyptus");
    }

    // Collar of larger leaves resting on the paper rim; tilt them up until they clear it.
    for _ in 0..12 + n / 2 {
        let mut r = rng.fork();
        let dir = cap_dir(&mut r, 1.1, 1.55);
        let base = c + dir * (rd * 0.62);
        let mut out = (dir + V3::Y * r.range(0.0, 0.3)).norm();
        // Salal-like ovate leaves: broad, round-tipped, widest below the middle.
        let len = r.range(0.3, 0.42);
        let width = len * r.range(0.5, 0.6);
        let col = greens[r.int(3)] * r.range(0.85, 1.1);
        let fits = |o: V3| {
            (1..=4).all(|k| wrap.clearance(base + o * (len * k as f32 / 4.0)) > width * 0.5 + 0.02)
                && leaf_probe(base, o, V3::Y, len, width).iter().all(|q| !hits_heads(*q, &heads, 0.8))
        };
        let mut ok = false;
        for _ in 0..8 {
            if fits(out) {
                ok = true;
                break;
            }
            out = (out + V3::Y * 0.2).norm();
        }
        if ok {
            flowers::leaf(m, base, out, V3::Y, len, width, 0.16, 0.06, 0.75, 0.7, col, (7, 10));
        }
    }

    // ---- 7. Paper and ribbon ----
    let mut wr = rng.fork();
    wrap.draw(m, &mut wr, hex(wcol.outer), hex(wcol.tissue));
    wrap.ribbon(m, hex(pal.ribbon));

    // ---- Name & recipe ----
    let mut nr = Rng::new(p.seed as u64 ^ 0xF10E_5F10);
    let name = format!("{} {}", ADJ[nr.int(ADJ.len())], NOUN[nr.int(NOUN.len())]);
    let mut parts: Vec<String> = KIND_NAMES
        .iter()
        .zip(counts)
        .filter(|(_, c)| *c > 0)
        .map(|((one, many), c)| format!("{c} {}", if c == 1 { one } else { many }))
        .collect();
    parts.extend(extras.iter().map(|s| s.to_string()));

    Info {
        name,
        recipe: parts.join(" · "),
        frame: [c.y + rd + 0.35, wrap.cut_y - 0.05, rd * 1.6 + 0.1, tie_y],
    }
}
