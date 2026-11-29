//! Quake 2 `.wal` textures.
//!
//! Layout (little endian): 32-byte name, width u32, height u32, four mip
//! offsets u32, 32-byte animation name, flags, contents, value (3 x i32).
//! The header is 100 bytes; mip 0 normally starts right after it. Pixels are
//! indices into the Quake 2 palette (not stored in the file).

use crate::{check_dims, rd_u32, DecodeError, Palette, Rgba};

const HEADER: usize = 100;

pub(crate) fn looks_like_wal(data: &[u8]) -> bool {
    if data.len() < HEADER {
        return false;
    }
    let (Ok(w), Ok(h), Ok(off)) = (rd_u32(data, 32), rd_u32(data, 36), rd_u32(data, 40)) else {
        return false;
    };
    if check_dims(w, h).is_err() || (off as usize) < HEADER {
        return false;
    }
    let end = (off as usize).checked_add(w as usize * h as usize);
    if end.map_or(true, |e| e > data.len()) {
        return false;
    }
    // Name: printable ASCII, NUL-terminated within 32 bytes.
    let name = &data[..32];
    let Some(nul) = name.iter().position(|&b| b == 0) else {
        return false;
    };
    name[..nul].iter().all(|&b| (0x20..0x7F).contains(&b))
}

/// Decode the largest mip of a WAL texture using the given Quake 2 palette.
pub fn decode_wal(data: &[u8], palette: &Palette) -> Result<Rgba, DecodeError> {
    if data.len() < HEADER {
        return Err(DecodeError::Truncated);
    }
    let w = rd_u32(data, 32)?;
    let h = rd_u32(data, 36)?;
    let off = rd_u32(data, 40)? as usize;
    check_dims(w, h)?;
    if off < HEADER {
        return Err(DecodeError::BadHeader("mip offset inside header"));
    }
    let count = w as usize * h as usize;
    let end = off.checked_add(count).ok_or(DecodeError::Truncated)?;
    let pixels = data.get(off..end).ok_or(DecodeError::Truncated)?;

    let mut img = Rgba::new(w, h);
    for (i, &idx) in pixels.iter().enumerate() {
        let c = palette.get(idx);
        img.data[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    }
    Ok(img)
}

#[cfg(test)]
pub(crate) fn make_wal(name: &str, w: u32, h: u32, pixels: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 100];
    d[..name.len()].copy_from_slice(name.as_bytes());
    d[32..36].copy_from_slice(&w.to_le_bytes());
    d[36..40].copy_from_slice(&h.to_le_bytes());
    d[40..44].copy_from_slice(&100u32.to_le_bytes());
    d.extend_from_slice(pixels);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_pixels_through_palette() {
        let pal = Palette::q1();
        let wal = make_wal("e1u1/test", 2, 2, &[0, 1, 4, 15]);
        let img = decode_wal(&wal, &pal).unwrap();
        assert_eq!((img.width, img.height), (2, 2));
        assert_eq!(img.pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(img.pixel(1, 0), [15, 15, 15, 255]);
        let c4 = pal.get(4);
        assert_eq!(img.pixel(0, 1), [c4[0], c4[1], c4[2], 255]);
    }

    #[test]
    fn rejects_truncated_pixels() {
        let wal = make_wal("x", 8, 8, &[0; 10]);
        assert_eq!(decode_wal(&wal, &Palette::q1()), Err(DecodeError::Truncated));
    }

    #[test]
    fn rejects_short_header() {
        assert_eq!(decode_wal(&[0; 50], &Palette::q1()), Err(DecodeError::Truncated));
    }

    #[test]
    fn rejects_huge_dimensions_without_allocating() {
        let mut wal = make_wal("x", 1, 1, &[0]);
        wal[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        wal[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(decode_wal(&wal, &Palette::q1()), Err(DecodeError::TooLarge));
    }

    #[test]
    fn rejects_offset_overflow() {
        let mut wal = make_wal("x", 4, 4, &[0; 16]);
        wal[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_wal(&wal, &Palette::q1()).is_err());
    }

    #[test]
    fn sniff_accepts_valid_and_rejects_garbage() {
        let wal = make_wal("e1u1/floor", 4, 4, &[7; 16]);
        assert!(looks_like_wal(&wal));
        assert!(!looks_like_wal(&[0xFF; 200]));
        assert!(!looks_like_wal(&[]));
    }
}
