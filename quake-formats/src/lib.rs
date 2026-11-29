//! Safe, dependency-free decoders for Quake image formats.
//!
//! Supported: Quake 2 `.wal`, `.pcx`, and Quake 1 `.lmp` (pics, raw palette,
//! raw colormap). Every decoder validates sizes against the input length and
//! a hard pixel limit, so hostile files cannot cause huge allocations.

mod image;
mod lmp;
mod pak;
mod palette;
mod pcx;
mod wal;

pub use image::{scale_to_fit, Rgba};
pub use lmp::decode_lmp;
pub use pak::{is_pak, pcx_palette, q2_palette_from_file, read_pak_entry};
pub use palette::{Palette, Q1_PALETTE_BYTES, Q2_PALETTE_BYTES};
pub use pcx::decode_pcx;
pub use wal::decode_wal;

/// Largest width or height accepted from any file.
pub const MAX_DIMENSION: u32 = 8192;
/// Largest pixel count accepted from any file.
pub const MAX_PIXELS: usize = 64 * 1024 * 1024 / 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// The data ended before the header or pixel data was complete.
    Truncated,
    /// The header is not valid for this format.
    BadHeader(&'static str),
    /// Valid file, but a variant this decoder does not handle.
    Unsupported(&'static str),
    /// Dimensions exceed the safety limits.
    TooLarge,
    /// A requested entry is not in the archive.
    NotFound,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecodeError::Truncated => write!(f, "file is truncated"),
            DecodeError::BadHeader(m) => write!(f, "bad header: {m}"),
            DecodeError::Unsupported(m) => write!(f, "unsupported: {m}"),
            DecodeError::TooLarge => write!(f, "image too large"),
            DecodeError::NotFound => write!(f, "entry not found in archive"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// The kinds of file the thumbnail provider can identify from content alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Pcx,
    Wal,
    Lmp,
}

/// Guess the format from content. Windows hands a thumbnail provider only a
/// stream (no file name), so this has to work from the bytes.
pub fn sniff(data: &[u8]) -> Format {
    if data.len() > 128 && data[0] == 0x0A && data[2] == 1 {
        return Format::Pcx;
    }
    if wal::looks_like_wal(data) {
        return Format::Wal;
    }
    Format::Lmp
}

/// Decode any supported file. `q2_palette` is used for WAL files.
pub fn decode_any(data: &[u8], q2_palette: &Palette) -> Result<Rgba, DecodeError> {
    match sniff(data) {
        Format::Pcx => decode_pcx(data),
        Format::Wal => decode_wal(data, q2_palette),
        Format::Lmp => decode_lmp(data, &Palette::q1()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_and_decode_each_format() {
        let q2 = Palette::q1(); // any palette works for the test
        let wal = wal::make_wal("e1u1/x", 2, 2, &[0, 1, 2, 3]);
        assert_eq!(sniff(&wal), Format::Wal);
        assert_eq!(decode_any(&wal, &q2).unwrap().width, 2);

        let pcx = pcx::make_pcx_256(2, 2, &[0, 1, 2, 3], Q1_PALETTE_BYTES);
        assert_eq!(sniff(&pcx), Format::Pcx);
        assert_eq!(decode_any(&pcx, &q2).unwrap().height, 2);

        let lmp = lmp::make_lmp(3, 1, &[0, 1, 2]);
        assert_eq!(sniff(&lmp), Format::Lmp);
        assert_eq!(decode_any(&lmp, &q2).unwrap().width, 3);
    }

    #[test]
    fn decode_any_never_panics_on_noise() {
        let q2 = Palette::q1();
        let mut seed = 0x1234_5678u32;
        for len in [0usize, 1, 7, 8, 99, 100, 127, 128, 129, 768, 1000, 16384, 16385] {
            let mut buf = vec![0u8; len];
            for b in buf.iter_mut() {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (seed >> 24) as u8;
            }
            let _ = decode_any(&buf, &q2);
            // Same noise but with a PCX/WAL-looking prefix.
            if len > 3 {
                buf[0] = 0x0A;
                buf[2] = 1;
                let _ = decode_any(&buf, &q2);
            }
        }
    }

    #[test]
    fn scale_downsamples_with_box_filter() {
        let mut img = Rgba::new(4, 4);
        for y in 0..4 {
            for x in 0..4 {
                img.set(x, y, if x < 2 { [0, 0, 0, 255] } else { [200, 100, 50, 255] });
            }
        }
        let s = scale_to_fit(&img, 2);
        assert_eq!((s.width, s.height), (2, 2));
        assert_eq!(s.pixel(0, 0), [0, 0, 0, 255]);
        assert_eq!(s.pixel(1, 1), [200, 100, 50, 255]);
    }

    #[test]
    fn scale_upsamples_nearest_and_keeps_aspect() {
        let mut img = Rgba::new(2, 1);
        img.set(0, 0, [10, 0, 0, 255]);
        img.set(1, 0, [0, 20, 0, 255]);
        let s = scale_to_fit(&img, 8);
        assert_eq!((s.width, s.height), (8, 4));
        assert_eq!(s.pixel(3, 2), [10, 0, 0, 255]);
        assert_eq!(s.pixel(4, 2), [0, 20, 0, 255]);
    }

    #[test]
    fn scale_does_not_bleed_transparent_colour() {
        let mut img = Rgba::new(2, 1);
        img.set(0, 0, [255, 0, 0, 0]); // transparent red
        img.set(1, 0, [0, 0, 255, 255]);
        let s = scale_to_fit(&img, 1);
        assert_eq!(&s.pixel(0, 0)[..3], &[0, 0, 255]);
    }

    #[test]
    fn scale_handles_non_square_downscale() {
        let img = Rgba::new(256, 64);
        let s = scale_to_fit(&img, 32);
        assert_eq!((s.width, s.height), (32, 8));
    }
}

pub(crate) fn check_dims(w: u32, h: u32) -> Result<(), DecodeError> {
    if w == 0 || h == 0 {
        return Err(DecodeError::BadHeader("zero dimension"));
    }
    if w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(DecodeError::TooLarge);
    }
    if (w as usize) * (h as usize) > MAX_PIXELS {
        return Err(DecodeError::TooLarge);
    }
    Ok(())
}

pub(crate) fn rd_u32(d: &[u8], off: usize) -> Result<u32, DecodeError> {
    d.get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(DecodeError::Truncated)
}

pub(crate) fn rd_u16(d: &[u8], off: usize) -> Result<u16, DecodeError> {
    d.get(off..off + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or(DecodeError::Truncated)
}
