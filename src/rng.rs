//! Deterministic SplitMix64 RNG: the same seed always grows the same bouquet.

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed ^ 0x5EED_F10E_1234_ABCD);
        r.next();
        r
    }

    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    /// Uniform integer in [0, n).
    pub fn int(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    /// An independent child stream, so one flower's randomness never shifts another's.
    pub fn fork(&mut self) -> Rng {
        Rng::new(self.next())
    }

    pub fn unit(&mut self) -> crate::math::V3 {
        let z = self.range(-1.0, 1.0);
        let a = self.range(0.0, core::f32::consts::TAU);
        let r = (1.0 - z * z).sqrt();
        crate::math::v3(r * a.cos(), z, r * a.sin())
    }
}
