pub(super) fn hash_text(text: &str) -> u32 {
    text.encode_utf16().fold(2_166_136_261, |hash, unit| {
        (hash ^ u32::from(unit)).wrapping_mul(16_777_619)
    })
}

pub(super) fn random_unit(text: &str, salt: u32) -> f64 {
    let mut value = hash_text(text) ^ salt.wrapping_add(1).wrapping_mul(0x9e37_79b1);
    value = (value ^ (value >> 16)).wrapping_mul(0x21f0_aaad);
    value = (value ^ (value >> 15)).wrapping_mul(0x735a_2d97);
    f64::from(value ^ (value >> 15)) / f64::from(u32::MAX)
}

pub(super) struct SeededRandom {
    state: u32,
}

impl SeededRandom {
    pub fn new(seed: &str) -> Self {
        Self {
            state: hash_text(seed).max(1),
        }
    }

    pub fn unit(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        f64::from(self.state) / 4_294_967_296.0
    }

    pub fn index(&mut self, length: usize) -> usize {
        (self.unit() * length as f64) as usize
    }
}
