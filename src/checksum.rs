const MOD_MASK: u32 = 0xffff;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollingChecksum {
    a: u32,
    b: u32,
    len: usize,
}

impl RollingChecksum {
    pub fn from_window(window: &[u8]) -> Self {
        let mut a = 0_u32;
        let mut b = 0_u32;
        for (index, byte) in window.iter().enumerate() {
            let value = u32::from(*byte);
            a = (a + value) & MOD_MASK;
            let weight = (window.len() - index) as u64;
            b = ((u64::from(b) + weight * u64::from(value)) & u64::from(MOD_MASK)) as u32;
        }
        Self {
            a,
            b,
            len: window.len(),
        }
    }

    pub fn value(&self) -> u32 {
        (self.b << 16) | self.a
    }

    pub fn roll(&mut self, outgoing: u8, incoming: u8) {
        let old = u32::from(outgoing);
        let new = u32::from(incoming);
        self.a = self.a.wrapping_sub(old).wrapping_add(new) & MOD_MASK;
        let removed = ((self.len as u64) * u64::from(old)) as u32;
        self.b = self.b.wrapping_sub(removed).wrapping_add(self.a) & MOD_MASK;
    }
}
