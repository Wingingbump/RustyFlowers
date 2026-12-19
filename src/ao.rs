//! Baked ambient occlusion.
//!
//! The finished mesh is splatted into a voxel occupancy grid; then for every vertex we march a
//! fixed set of rays over the hemisphere on each side of the surface and count how many hit
//! something nearby. Creases between petals, cupped flower centers, gaps between heads and the
//! inside of the paper all darken softly — the main thing that makes the render read as "real".
//! Two values per vertex (front side, back side) because petals and paper are seen from both.

use crate::math::*;
use crate::mesh::STRIDE;

const GRID: f32 = 112.0;
const DIRS: usize = 11;
/// Ray sample distances, in voxels.
const STEPS: [f32; 6] = [1.0, 2.2, 3.8, 6.0, 9.0, 13.0];

pub fn bake(verts: &[f32], idx: &[u32], out: &mut Vec<f32>) {
    out.clear();
    let n = verts.len() / STRIDE;
    if n == 0 {
        return;
    }
    let pos = |i: usize| v3(verts[i * STRIDE], verts[i * STRIDE + 1], verts[i * STRIDE + 2]);

    let (mut lo, mut hi) = (V3::ONE * f32::MAX, V3::ONE * f32::MIN);
    for i in 0..n {
        let p = pos(i);
        lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    lo = lo - V3::ONE * 0.05;
    hi = hi + V3::ONE * 0.05;
    let ext = hi - lo;
    let vs = ext.x.max(ext.y).max(ext.z) / GRID;
    let inv = 1.0 / vs;
    let (nx, ny, nz) = (
        (ext.x * inv) as usize + 1,
        (ext.y * inv) as usize + 1,
        (ext.z * inv) as usize + 1,
    );
    let mut occ = vec![false; nx * ny * nz];
    let cell = |p: V3| -> Option<usize> {
        let q = (p - lo) * inv;
        if q.x < 0.0 || q.y < 0.0 || q.z < 0.0 {
            return None;
        }
        let (i, j, k) = (q.x as usize, q.y as usize, q.z as usize);
        if i >= nx || j >= ny || k >= nz {
            return None;
        }
        Some((k * ny + j) * nx + i)
    };

    // Splat every triangle densely enough that no voxel it crosses is missed.
    for tri in idx.chunks_exact(3) {
        let (a, b, c) = (pos(tri[0] as usize), pos(tri[1] as usize), pos(tri[2] as usize));
        let e = (b - a).len().max((c - a).len()).max((c - b).len());
        let k = ((e * inv * 1.5).ceil() as usize).clamp(1, 16);
        let kf = k as f32;
        for i in 0..=k {
            for j in 0..=(k - i) {
                let p = a + (b - a) * (i as f32 / kf) + (c - a) * (j as f32 / kf);
                if let Some(ci) = cell(p) {
                    occ[ci] = true;
                }
            }
        }
    }
    let hit = |p: V3| cell(p).is_some_and(|ci| occ[ci]);

    // Cosine-weighted hemisphere directions (skipping near-grazing ones, which would
    // just re-hit the surface the vertex sits on).
    let dirs: Vec<V3> = (0..DIRS)
        .map(|i| {
            let t = (i as f32 + 0.5) / DIRS as f32 * 0.88;
            let r = t.sqrt();
            let a = i as f32 * 2.399_963;
            v3(r * a.cos(), r * a.sin(), (1.0 - t).sqrt())
        })
        .collect();

    out.reserve(n * 2);
    for i in 0..n {
        let p = pos(i);
        let nr = v3(verts[i * STRIDE + 3], verts[i * STRIDE + 4], verts[i * STRIDE + 5]);
        for side in [1.0f32, -1.0] {
            let nn = nr * side;
            let bs = Basis::from_axis(nn);
            let origin = p + nn * (vs * 1.3);
            let mut occl = 0.0;
            for d in &dirs {
                let w = bs.u * d.x + bs.v * d.y + bs.w * d.z;
                for (s, dist) in STEPS.iter().enumerate() {
                    if hit(origin + w * (dist * vs)) {
                        // Nearby hits occlude fully, distant ones only partly.
                        occl += 1.0 - s as f32 * 0.12;
                        break;
                    }
                }
            }
            out.push(1.0 - occl / DIRS as f32);
        }
    }
}
