//! Quake 1 `.lmp` lumps.
//!
//! Three shapes are recognised:
//! * a picture: width u32, height u32, then width*height palette indices
//!   (index 255 is transparent);
//! * a raw palette: exactly 768 bytes, shown as a 16x16 swatch grid;
//! * a raw colormap: 64 light levels x 256 colours (16384 bytes, or 16385 with
//!   the trailing byte some files carry), shown as a 256x64 strip.

use crate::{check_dims, rd_u32, DecodeError, Palette, Rgba};

pub fn decode_lmp(data: &[u8], palette: &Palette) -> Result<Rgba, DecodeError> {
    match data.len() {
        0..=7 => Err(DecodeError::Truncated),
        768 => Ok(palette_swatch(data)),
        16384 | 16385 => Ok(colormap_strip(data, palette)),
        _ => decode_pic(data, palette),
    }
}

fn decode_pic(data: &[u8], palette: &Palette) -> Result<Rgba, DecodeError> {
    let w = rd_u32(data, 0)?;
    let h = rd_u32(data, 4)?;
    check_dims(w, h)?;
    let count = w as usize * h as usize;
    let end = 8usize.checked_add(count).ok_or(DecodeError::Truncated)?;
    let pixels = data.get(8..end).ok_or(DecodeError::Truncated)?;

    let mut img = Rgba::new(w, h);
    for (i, &idx) in pixels.iter().enumerate() {
        let c = palette.get(idx);
        let a = if idx == 255 { 0 } else { 255 };
        img.data[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], a]);
    }
    Ok(img)
}

fn palette_swatch(data: &[u8]) -> Rgba {
    let mut img = Rgba::new(16, 16);
    for i in 0..256usize {
        let p = [data[i * 3], data[i * 3 + 1], data[i * 3 + 2], 255];
        img.set((i % 16) as u32, (i / 16) as u32, p);
    }
    img
}

fn colormap_strip(data: &[u8], palette: &Palette) -> Rgba {
    let mut img = Rgba::new(256, 64);
    for (i, &idx) in data[..16384].iter().enumerate() {
        let c = palette.get(idx);
        img.set((i % 256) as u32, (i / 256) as u32, [c[0], c[1], c[2], 255]);
    }
    img
}

#[cfg(test)]
pub(crate) fn make_lmp(w: u32, h: u32, pixels: &[u8]) -> Vec<u8> {
    let mut d = Vec::new();
    d.extend_from_slice(&w.to_le_bytes());
    d.extend_from_slice(&h.to_le_bytes());
    d.extend_from_slice(pixels);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_pic_and_marks_255_transparent() {
        let lmp = make_lmp(2, 1, &[1, 255]);
        let img = decode_lmp(&lmp, &Palette::q1()).unwrap();
        assert_eq!(img.pixel(0, 0), [15, 15, 15, 255]);
        assert_eq!(img.pixel(1, 0)[3], 0);
    }

    #[test]
    fn raw_palette_becomes_16x16_swatch() {
        let img = decode_lmp(crate::Q1_PALETTE_BYTES, &Palette::q1()).unwrap();
        assert_eq!((img.width, img.height), (16, 16));
        assert_eq!(img.pixel(1, 0), [15, 15, 15, 255]);
        assert_eq!(img.pixel(15, 15), [159, 91, 83, 255]);
    }

    #[test]
    fn raw_colormap_becomes_256x64_strip() {
        let mut cm = vec![0u8; 16384];
        cm[256] = 1; // row 1, column 0
        let img = decode_lmp(&cm, &Palette::q1()).unwrap();
        assert_eq!((img.width, img.height), (256, 64));
        assert_eq!(img.pixel(0, 1), [15, 15, 15, 255]);
        let img = decode_lmp(&[cm, vec![0]].concat(), &Palette::q1()).unwrap();
        assert_eq!(img.height, 64);
    }

    #[test]
    fn rejects_truncated_pic() {
        let lmp = make_lmp(10, 10, &[0; 20]);
        assert_eq!(decode_lmp(&lmp, &Palette::q1()), Err(DecodeError::Truncated));
    }

    #[test]
    fn rejects_garbage_and_tiny_input() {
        assert!(decode_lmp(&[], &Palette::q1()).is_err());
        assert!(decode_lmp(&[1, 2, 3], &Palette::q1()).is_err());
        assert!(decode_lmp(&[0xFF; 100], &Palette::q1()).is_err());
    }

    #[test]
    fn rejects_zero_and_huge_dimensions() {
        assert!(decode_lmp(&make_lmp(0, 5, &[0; 20]), &Palette::q1()).is_err());
        let huge = make_lmp(u32::MAX, u32::MAX, &[0; 20]);
        assert_eq!(decode_lmp(&huge, &Palette::q1()), Err(DecodeError::TooLarge));
    }
}
