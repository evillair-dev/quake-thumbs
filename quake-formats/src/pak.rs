//! Reading single entries out of a Quake `.pak` archive.
//!
//! Layout (little endian): magic `PACK`, directory offset i32, directory
//! length i32. The directory is an array of 64-byte entries: a 56-byte
//! NUL-padded name, then file offset i32 and file length i32.

use crate::{DecodeError, Palette};

const ENTRY: usize = 64;

pub fn is_pak(data: &[u8]) -> bool {
    data.len() >= 12 && &data[..4] == b"PACK"
}

/// Find `name` (case-insensitive, `/` or `\` separators) and return its bytes.
pub fn read_pak_entry<'a>(pak: &'a [u8], name: &str) -> Result<&'a [u8], DecodeError> {
    if !is_pak(pak) {
        return Err(DecodeError::BadHeader("not a PAK file"));
    }
    let dir_off = i32_at(pak, 4)?;
    let dir_len = i32_at(pak, 8)?;
    let dir = slice(pak, dir_off, dir_len)?;
    let want = normalize(name.as_bytes());

    for entry in dir.chunks_exact(ENTRY) {
        let raw = &entry[..56];
        let end = raw.iter().position(|&b| b == 0).unwrap_or(56);
        if normalize(&raw[..end]) == want {
            let off = i32_at(entry, 56)?;
            let len = i32_at(entry, 60)?;
            return slice(pak, off, len);
        }
    }
    Err(DecodeError::NotFound)
}

fn normalize(s: &[u8]) -> Vec<u8> {
    s.iter().map(|&b| if b == b'\\' { b'/' } else { b.to_ascii_lowercase() }).collect()
}

fn i32_at(d: &[u8], off: usize) -> Result<usize, DecodeError> {
    let b = d.get(off..off + 4).ok_or(DecodeError::Truncated)?;
    let v = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    usize::try_from(v).map_err(|_| DecodeError::BadHeader("negative offset or length"))
}

fn slice(d: &[u8], off: usize, len: usize) -> Result<&[u8], DecodeError> {
    let end = off.checked_add(len).ok_or(DecodeError::Truncated)?;
    d.get(off..end).ok_or(DecodeError::Truncated)
}

/// The 256-colour palette stored at the end of a PCX file (0x0C marker, then
/// 768 bytes).
pub fn pcx_palette(data: &[u8]) -> Result<Palette, DecodeError> {
    if data.len() < 128 + 769 || data[0] != 0x0A {
        return Err(DecodeError::BadHeader("not a 256-colour PCX"));
    }
    let marker = data.len() - 769;
    if data[marker] != 0x0C {
        return Err(DecodeError::Unsupported("PCX without 256-colour palette"));
    }
    Palette::from_bytes(&data[marker + 1..]).ok_or(DecodeError::Truncated)
}

/// Get the Quake 2 palette from either a `pak0.pak` (reads
/// `pics/colormap.pcx`) or a loose 256-colour PCX.
pub fn q2_palette_from_file(data: &[u8]) -> Result<Palette, DecodeError> {
    if is_pak(data) {
        pcx_palette(read_pak_entry(data, "pics/colormap.pcx")?)
    } else {
        pcx_palette(data)
    }
}

#[cfg(test)]
pub(crate) fn make_pak(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut dir = Vec::new();
    for (name, bytes) in entries {
        let off = 12 + body.len();
        body.extend_from_slice(bytes);
        let mut e = [0u8; ENTRY];
        e[..name.len()].copy_from_slice(name.as_bytes());
        e[56..60].copy_from_slice(&(off as i32).to_le_bytes());
        e[60..64].copy_from_slice(&(bytes.len() as i32).to_le_bytes());
        dir.extend_from_slice(&e);
    }
    let mut out = b"PACK".to_vec();
    out.extend_from_slice(&((12 + body.len()) as i32).to_le_bytes());
    out.extend_from_slice(&(dir.len() as i32).to_le_bytes());
    out.extend_from_slice(&body);
    out.extend_from_slice(&dir);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pcx::make_pcx_256;

    fn pal() -> [u8; 768] {
        let mut p = [0u8; 768];
        for (i, b) in p.iter_mut().enumerate() {
            *b = (i * 5 % 256) as u8;
        }
        p
    }

    #[test]
    fn finds_entry_case_insensitively() {
        let pak = make_pak(&[("sound/a.wav", b"xx"), ("Pics/ColorMap.PCX", b"hello")]);
        assert_eq!(read_pak_entry(&pak, "pics/colormap.pcx").unwrap(), b"hello");
        assert_eq!(read_pak_entry(&pak, "pics\\colormap.pcx").unwrap(), b"hello");
        assert_eq!(read_pak_entry(&pak, "nope"), Err(DecodeError::NotFound));
    }

    #[test]
    fn palette_from_pak_and_from_loose_pcx_agree() {
        let pcx = make_pcx_256(2, 2, &[0, 1, 2, 3], &pal());
        let pak = make_pak(&[("pics/colormap.pcx", &pcx)]);
        let from_pak = q2_palette_from_file(&pak).unwrap();
        let from_pcx = q2_palette_from_file(&pcx).unwrap();
        assert_eq!(from_pak.as_bytes(), &pal());
        assert_eq!(from_pcx.as_bytes(), &pal());
    }

    #[test]
    fn pak_without_colormap_is_not_found() {
        let pak = make_pak(&[("sound/a.wav", b"xx")]);
        assert_eq!(q2_palette_from_file(&pak).err(), Some(DecodeError::NotFound));
    }

    #[test]
    fn hostile_pak_headers_are_rejected_not_panicked() {
        let mut pak = make_pak(&[("pics/colormap.pcx", b"abc")]);
        // Directory offset far past the end.
        pak[4..8].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(read_pak_entry(&pak, "pics/colormap.pcx").is_err());
        // Negative directory length.
        let mut pak = make_pak(&[("pics/colormap.pcx", b"abc")]);
        pak[8..12].copy_from_slice(&(-64i32).to_le_bytes());
        assert!(read_pak_entry(&pak, "pics/colormap.pcx").is_err());
        // Entry that points outside the file.
        let mut pak = make_pak(&[("pics/colormap.pcx", b"abc")]);
        let dir = u32::from_le_bytes([pak[4], pak[5], pak[6], pak[7]]) as usize;
        pak[dir + 60..dir + 64].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(read_pak_entry(&pak, "pics/colormap.pcx").is_err());
        // Truncated header.
        assert!(read_pak_entry(b"PACK", "x").is_err());
    }

    #[test]
    fn rejects_files_that_are_neither() {
        assert!(q2_palette_from_file(&[0u8; 2000]).is_err());
        assert!(q2_palette_from_file(&[]).is_err());
    }
}
