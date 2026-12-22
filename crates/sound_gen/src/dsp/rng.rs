//! A small deterministic random generator, so every sound comes out the same on every machine and
//! the disk cache stays valid.

#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // One round of splitmix64 so that nearby seeds give unrelated streams.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ (z >> 31)) | 1)
    }

    /// A generator for one named sound and one of its variants.
    pub fn named(name: &str, variant: u32) -> Self {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in name.bytes().chain(variant.to_le_bytes()) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        Self::new(hash)
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[0, 1)`.
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / 16_777_216.0
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.f32() * 2.0 - 1.0
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.f32()
    }

    /// Roughly normal with standard deviation 1 (sum of four uniforms).
    pub fn gauss(&mut self) -> f32 {
        (self.f32() + self.f32() + self.f32() + self.f32() - 2.0) * 1.732
    }

    pub fn chance(&mut self, probability: f32) -> bool {
        self.f32() < probability
    }

    /// A number below `n`.
    pub fn index(&mut self, n: usize) -> usize {
        ((self.f32() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_name_same_numbers_other_variant_other_numbers() {
        let mut a = Rng::named("shot", 0);
        let mut b = Rng::named("shot", 0);
        let mut c = Rng::named("shot", 1);
        let (x, y, z) = (a.f32(), b.f32(), c.f32());
        assert_eq!(x, y);
        assert_ne!(x, z);
    }

    #[test]
    fn uniform_numbers_stay_in_range_and_centre_on_half() {
        let mut rng = Rng::new(7);
        let sum: f32 = (0..20_000)
            .map(|_| {
                let v = rng.f32();
                assert!((0.0..1.0).contains(&v));
                v
            })
            .sum();
        assert!((sum / 20_000.0 - 0.5).abs() < 0.01);
    }
}
