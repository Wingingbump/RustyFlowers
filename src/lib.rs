//! Rusty Flowers — a procedural 3D bouquet generator.
//!
//! All geometry (petals, stems, leaves, paper, ribbon) and the camera are computed here in
//! Rust and exported through a plain C ABI, so the WebAssembly module needs no bindgen glue.
//! The page reads the vertex/index buffers straight out of wasm memory and draws them with WebGL2.

mod ao;
mod bouquet;
mod flowers;
mod math;
mod mesh;
mod rng;
mod wrap;

use std::cell::RefCell;

pub use bouquet::{Info, Params, build};
pub use mesh::{Mesh, STRIDE};

const FOV: f32 = 0.61; // ~35 degrees

struct State {
    mesh: Mesh,
    ao: Vec<f32>,
    name: String,
    recipe: String,
    frame: [f32; 4],
    cam: [f32; 19],
    light: [f32; 19],
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        mesh: Mesh::default(),
        ao: Vec::new(),
        name: String::new(),
        recipe: String::new(),
        frame: [0.0; 4],
        cam: [0.0; 19],
        light: [0.0; 19],
    });
}

/// Grow a bouquet. Returns the vertex count. `open` (0..1) only changes how far the
/// petals have opened, so it can be animated without changing the arrangement.
#[unsafe(no_mangle)]
pub extern "C" fn generate(seed: u32, count: u32, palette: u32, wrap: u32, open: f32) -> u32 {
    STATE.with_borrow_mut(|s| {
        s.mesh.clear();
        let info = build(&mut s.mesh, &Params { seed, count, palette, wrap, open });
        s.name = info.name;
        s.recipe = info.recipe;
        s.frame = info.frame;
        s.mesh.vcount()
    })
}

/// Make every flower one variety (index in bouquet KINDS order), or -1 for the palette's mix.
#[unsafe(no_mangle)]
pub extern "C" fn set_solo(kind: i32) {
    bouquet::SOLO.store(kind, std::sync::atomic::Ordering::Relaxed);
}

/// Bake ambient occlusion for the current mesh: two floats per vertex (front, back).
/// Bake once with the flowers fully open; the same values are reused while they bloom,
/// since opening never changes the vertex layout. Returns the number of floats.
#[unsafe(no_mangle)]
pub extern "C" fn bake_ao() -> u32 {
    STATE.with_borrow_mut(|s| {
        let st = &mut *s;
        ao::bake(&st.mesh.verts, &st.mesh.idx, &mut st.ao);
        st.ao.len() as u32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn ao_ptr() -> *const f32 {
    STATE.with_borrow(|s| s.ao.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn vertex_ptr() -> *const f32 {
    STATE.with_borrow(|s| s.mesh.verts.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn vertex_len() -> u32 {
    STATE.with_borrow(|s| s.mesh.verts.len() as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn index_ptr() -> *const u32 {
    STATE.with_borrow(|s| s.mesh.idx.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn index_len() -> u32 {
    STATE.with_borrow(|s| s.mesh.idx.len() as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn name_ptr() -> *const u8 {
    STATE.with_borrow(|s| s.name.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn name_len() -> u32 {
    STATE.with_borrow(|s| s.name.len() as u32)
}
#[unsafe(no_mangle)]
pub extern "C" fn recipe_ptr() -> *const u8 {
    STATE.with_borrow(|s| s.recipe.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn recipe_len() -> u32 {
    STATE.with_borrow(|s| s.recipe.len() as u32)
}
/// [top y, bottom y, radius, tie y]
#[unsafe(no_mangle)]
pub extern "C" fn frame_ptr() -> *const f32 {
    STATE.with_borrow(|s| s.frame.as_ptr())
}
#[unsafe(no_mangle)]
pub extern "C" fn fov() -> f32 {
    FOV
}

/// Orbit camera. Returns a pointer to 19 floats: view-projection matrix (16) + eye (3).
#[unsafe(no_mangle)]
pub extern "C" fn camera(yaw: f32, pitch: f32, dist: f32, aspect: f32, target_y: f32) -> *const f32 {
    use math::*;
    let target = v3(0.0, target_y, 0.0);
    let eye = target + v3(pitch.cos() * yaw.sin(), pitch.sin(), pitch.cos() * yaw.cos()) * dist;
    let vp = mul(&perspective(FOV, aspect, 0.1, 100.0), &look_at(eye, target, V3::Y));
    STATE.with_borrow_mut(|s| {
        s.cam[..16].copy_from_slice(&vp);
        s.cam[16..].copy_from_slice(&[eye.x, eye.y, eye.z]);
        s.cam.as_ptr()
    })
}

/// Directional "sun" camera for the shadow map, covering a sphere of radius `half` around
/// (0, center_y, 0). Returns 19 floats: light view-projection (16) + direction toward the light (3).
#[unsafe(no_mangle)]
pub extern "C" fn light(center_y: f32, half: f32) -> *const f32 {
    use math::*;
    let dir = v3(-0.45, 0.85, 0.55).norm();
    let target = v3(0.0, center_y, 0.0);
    let eye = target + dir * (half * 3.0);
    let vp = mul(&ortho(half, 0.1, half * 6.0), &look_at(eye, target, V3::Y));
    STATE.with_borrow_mut(|s| {
        s.light[..16].copy_from_slice(&vp);
        s.light[16..].copy_from_slice(&[dir.x, dir.y, dir.z]);
        s.light.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bouquets_are_valid_and_deterministic() {
        for seed in [0u32, 1, 42, 9999, u32::MAX] {
            for palette in 0..6 {
                let mut m = Mesh::default();
                let info = build(&mut m, &Params { seed, count: 15, palette, wrap: palette, open: 1.0 });
                assert!(!info.name.is_empty() && !info.recipe.is_empty());
                let vc = m.vcount();
                assert!(vc > 1000);
                assert!(m.verts.iter().all(|f| f.is_finite()), "NaN in seed {seed}");
                assert!(m.idx.iter().all(|&i| i < vc));

                // Below the tie, stems form a tight, evenly cut bundle (no splaying).
                for v in m.verts.chunks_exact(STRIDE) {
                    let is_stem = v[12] == 5.0;
                    if is_stem && v[1] < info.frame[3] - 0.05 {
                        assert!((v[0] * v[0] + v[2] * v[2]).sqrt() < 0.25, "stem splays out, seed {seed}");
                        assert!(v[1] > info.frame[1] - 0.03, "stem below the cut, seed {seed}");
                    }
                }

                // Opening the flowers must not change topology.
                let mut m2 = Mesh::default();
                build(&mut m2, &Params { seed, count: 15, palette, wrap: palette, open: 0.1 });
                assert_eq!(m.idx, m2.idx);
            }
        }
    }

    #[test]
    fn report_size() {
        let mut m = Mesh::default();
        let t = std::time::Instant::now();
        let info = build(&mut m, &Params { seed: 7, count: 30, palette: 4, wrap: 0, open: 1.0 });
        let built = t.elapsed();
        let t = std::time::Instant::now();
        let mut ao_buf = Vec::new();
        ao::bake(&m.verts, &m.idx, &mut ao_buf);
        println!(
            "{} — {} | {} verts, {} tris, built in {:?}, AO baked in {:?}",
            info.name, info.recipe, m.vcount(), m.idx.len() / 3, built, t.elapsed()
        );
        assert_eq!(ao_buf.len(), m.vcount() as usize * 2);
        assert!(ao_buf.iter().all(|a| (0.0..=1.0).contains(a)));
        let mean: f32 = ao_buf.iter().sum::<f32>() / ao_buf.len() as f32;
        println!("mean AO {mean:.3}");
    }
}
