//! ZSoft PCX images as used by Quake 2.
//!
//! Supported: 8 bits per pixel with one plane (256-colour, palette stored in
//! the last 769 bytes behind a 0x0C marker) and three planes (24-bit RGB).
//! Quake 2 only uses the first kind. Other variants report `Unsupported`.

use crate::{check_dims, rd_u16, DecodeError, Rgba};

const HEADER: usize = 128;

pub fn decode_pcx(data: &[u8]) -> Result<Rgba, DecodeError> {
    if data.len() < HEADER {
        return Err(DecodeError::Truncated);
    }
    if data[0] != 0x0A {
        return Err(DecodeError::BadHeader("not a PCX file"));
    }
    if data[2] != 1 {
        return Err(DecodeError::Unsupported("PCX without RLE encoding"));
    }
    let bpp = data[3];
    let (xmin, ymin) = (rd_u16(data, 4)? as u32, rd_u16(data, 6)? as u32);
    let (xmax, ymax) = (rd_u16(data, 8)? as u32, rd_u16(data, 10)? as u32);
    if xmax < xmin || ymax < ymin {
        return Err(DecodeError::BadHeader("inverted window"));
    }
    let (w, h) = (xmax - xmin + 1, ymax - ymin + 1);
    check_dims(w, h)?;
    let planes = data[65] as usize;
    let bpl = rd_u16(data, 66)? as usize;

    if bpp != 8 {
        return Err(DecodeError::Unsupported("PCX with fewer than 8 bits per pixel"));
    }
    if planes != 1 && planes != 3 {
        return Err(DecodeError::Unsupported("PCX plane count"));
    }
    if bpl < w as usize {
        return Err(DecodeError::BadHeader("bytes per line smaller than width"));
    }

    let (pal, data_end) = if planes == 1 {
        let marker = data
            .len()
            .checked_sub(769)
            .filter(|&m| m >= HEADER && data[m] == 0x0C)
            .ok_or(DecodeError::Unsupported("PCX without 256-colour palette"))?;
        (Some(&data[marker + 1..]), marker)
    } else {
        (None, data.len())
    };

    let total = h as usize * planes * bpl;
    let raw = rle_decode(&data[HEADER..data_end], total)?;

    let mut img = Rgba::new(w, h);
    for y in 0..h as usize {
        let row = &raw[y * planes * bpl..(y + 1) * planes * bpl];
        for x in 0..w as usize {
            let px = match pal {
                Some(pal) => {
                    let i = row[x] as usize * 3;
                    [pal[i], pal[i + 1], pal[i + 2], 255]
                }
                None => [row[x], row[bpl + x], row[2 * bpl + x], 255],
            };
            img.set(x as u32, y as u32, px);
        }
    }
    Ok(img)
}

fn rle_decode(src: &[u8], total: usize) -> Result<Vec<u8>, DecodeError> {
    let mut out = Vec::with_capacity(total);
    let mut i = 0;
    while out.len() < total {
        let b = *src.get(i).ok_or(DecodeError::Truncated)?;
        i += 1;
        if b & 0xC0 == 0xC0 {
            let run = (b & 0x3F) as usize;
            let v = *src.get(i).ok_or(DecodeError::Truncated)?;
            i += 1;
            let n = run.min(total - out.len());
            out.resize(out.len() + n, v);
        } else {
            out.push(b);
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) fn make_pcx_256(w: u16, h: u16, pixels: &[u8], palette: &[u8; 768]) -> Vec<u8> {
    let mut d = vec![0u8; HEADER];
    d[0] = 0x0A;
    d[1] = 5;
    d[2] = 1;
    d[3] = 8;
    d[8..10].copy_from_slice(&(w - 1).to_le_bytes());
    d[10..12].copy_from_slice(&(h - 1).to_le_bytes());
    d[65] = 1;
    d[66..68].copy_from_slice(&w.to_le_bytes());
    // Encode every byte as an explicit run of 1 when >= 0xC0, else raw.
    for &p in pixels {
        if p >= 0xC0 {
            d.push(0xC1);
        }
        d.push(p);
    }
    d.push(0x0C);
    d.extend_from_slice(palette);
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_palette() -> [u8; 768] {
        let mut p = [0u8; 768];
        for i in 0..256 {
            p[i * 3] = i as u8;
            p[i * 3 + 1] = (255 - i) as u8;
            p[i * 3 + 2] = 7;
        }
        p
    }

    #[test]
    fn decodes_256_colour_with_embedded_palette() {
        let pcx = make_pcx_256(3, 2, &[0, 1, 2, 3, 200, 255], &test_palette());
        let img = decode_pcx(&pcx).unwrap();
        assert_eq!((img.width, img.height), (3, 2));
        assert_eq!(img.pixel(1, 0), [1, 254, 7, 255]);
        assert_eq!(img.pixel(1, 1), [200, 55, 7, 255]);
        assert_eq!(img.pixel(2, 1), [255, 0, 7, 255]);
    }

    #[test]
    fn expands_rle_runs() {
        let mut d = make_pcx_256(4, 1, &[], &test_palette());
        // Insert one run of 4 x index 9 before the palette marker.
        let marker = d.len() - 769;
        d.splice(marker..marker, [0xC4, 9]);
        let img = decode_pcx(&d).unwrap();
        for x in 0..4 {
            assert_eq!(img.pixel(x, 0), [9, 246, 7, 255]);
        }
    }

    #[test]
    fn decodes_24_bit_planar() {
        let mut d = vec![0u8; HEADER];
        d[0] = 0x0A;
        d[2] = 1;
        d[3] = 8;
        d[8..10].copy_from_slice(&1u16.to_le_bytes()); // width 2
        d[10..12].copy_from_slice(&0u16.to_le_bytes()); // height 1
        d[65] = 3;
        d[66..68].copy_from_slice(&2u16.to_le_bytes());
        d.extend_from_slice(&[10, 20, 30, 40, 50, 60]); // R R, G G, B B
        let img = decode_pcx(&d).unwrap();
        assert_eq!(img.pixel(0, 0), [10, 30, 50, 255]);
        assert_eq!(img.pixel(1, 0), [20, 40, 60, 255]);
    }

    #[test]
    fn rejects_missing_palette() {
        let mut pcx = make_pcx_256(2, 2, &[1, 2, 3, 4], &test_palette());
        let marker = pcx.len() - 769;
        pcx[marker] = 0;
        assert!(matches!(decode_pcx(&pcx), Err(DecodeError::Unsupported(_))));
    }

    #[test]
    fn rejects_truncated_data() {
        let pcx = make_pcx_256(8, 8, &[1; 4], &test_palette());
        assert_eq!(decode_pcx(&pcx), Err(DecodeError::Truncated));
    }

    #[test]
    fn rejects_huge_dimensions() {
        let mut pcx = make_pcx_256(2, 2, &[1; 4], &test_palette());
        pcx[8..10].copy_from_slice(&u16::MAX.to_le_bytes());
        pcx[10..12].copy_from_slice(&u16::MAX.to_le_bytes());
        assert_eq!(decode_pcx(&pcx), Err(DecodeError::TooLarge));
    }

    #[test]
    fn rejects_wrong_magic_and_short_files() {
        assert!(decode_pcx(&[0u8; 200]).is_err());
        assert_eq!(decode_pcx(&[0x0A; 10]), Err(DecodeError::Truncated));
    }

    #[test]
    fn run_longer_than_image_is_clamped() {
        let mut d = make_pcx_256(2, 1, &[], &test_palette());
        let marker = d.len() - 769;
        d.splice(marker..marker, [0xFF, 5]); // run of 63, only 2 needed
        let img = decode_pcx(&d).unwrap();
        assert_eq!(img.pixel(1, 0), [5, 250, 7, 255]);
    }
}
