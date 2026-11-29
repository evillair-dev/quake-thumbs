/// The standard Quake 1 palette (`gfx/palette.lmp`), 256 RGB triples.
pub const Q1_PALETTE_BYTES: &[u8; 768] = include_bytes!("../assets/q1_palette.lmp");

/// The Quake 2 palette, 256 RGB triples (`assets/q2_palette.bin`).
pub const Q2_PALETTE_BYTES: &[u8; 768] = include_bytes!("../assets/q2_palette.bin");

/// A 256-entry RGB palette.
#[derive(Clone)]
pub struct Palette {
    rgb: [u8; 768],
}

impl Palette {
    /// Build a palette from exactly 768 bytes (R, G, B for each of 256 colors).
    pub fn from_bytes(bytes: &[u8]) -> Option<Palette> {
        let rgb: [u8; 768] = bytes.try_into().ok()?;
        Some(Palette { rgb })
    }

    /// The standard Quake 1 palette.
    pub fn q1() -> Palette {
        Palette { rgb: *Q1_PALETTE_BYTES }
    }

    /// The standard Quake 2 palette.
    pub fn q2() -> Palette {
        Palette { rgb: *Q2_PALETTE_BYTES }
    }

    /// Color for an index.
    pub fn get(&self, index: u8) -> [u8; 3] {
        let i = index as usize * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    pub fn as_bytes(&self) -> &[u8; 768] {
        &self.rgb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_palettes_have_black_at_index_zero() {
        assert_eq!(Palette::q1().get(0), [0, 0, 0]);
        assert_eq!(Palette::q2().get(0), [0, 0, 0]);
    }
}
