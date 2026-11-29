/// A decoded image: 8-bit RGBA, top row first, not premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl Rgba {
    pub fn new(width: u32, height: u32) -> Rgba {
        Rgba { width, height, data: vec![0; width as usize * height as usize * 4] }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }

    pub fn set(&mut self, x: u32, y: u32, p: [u8; 4]) {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.data[i..i + 4].copy_from_slice(&p);
    }
}

/// Scale so the image fits inside `max` x `max`, keeping the aspect ratio.
///
/// Upscaling uses nearest-neighbour (keeps pixel art crisp); downscaling
/// averages the covered source pixels (box filter) so detailed textures do
/// not alias. Alpha is averaged premultiplied so transparent pixels do not
/// bleed their colour.
pub fn scale_to_fit(src: &Rgba, max: u32) -> Rgba {
    let max = max.max(1);
    let (w, h) = (src.width, src.height);
    if w == 0 || h == 0 {
        return src.clone();
    }
    let scale = (max as f64 / w as f64).min(max as f64 / h as f64);
    let nw = ((w as f64 * scale).round() as u32).clamp(1, max);
    let nh = ((h as f64 * scale).round() as u32).clamp(1, max);
    if nw == w && nh == h {
        return src.clone();
    }
    let mut out = Rgba::new(nw, nh);
    if nw >= w && nh >= h {
        for y in 0..nh {
            let sy = ((y as u64 * h as u64) / nh as u64) as u32;
            for x in 0..nw {
                let sx = ((x as u64 * w as u64) / nw as u64) as u32;
                out.set(x, y, src.pixel(sx, sy));
            }
        }
        return out;
    }
    for y in 0..nh {
        let y0 = ((y as u64 * h as u64) / nh as u64) as u32;
        let y1 = ((((y + 1) as u64 * h as u64) + nh as u64 - 1) / nh as u64).min(h as u64) as u32;
        let y1 = y1.max(y0 + 1).min(h);
        for x in 0..nw {
            let x0 = ((x as u64 * w as u64) / nw as u64) as u32;
            let x1 = ((((x + 1) as u64 * w as u64) + nw as u64 - 1) / nw as u64).min(w as u64) as u32;
            let x1 = x1.max(x0 + 1).min(w);
            let (mut r, mut g, mut b, mut a, mut n) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = src.pixel(sx, sy);
                    let pa = p[3] as u64;
                    r += p[0] as u64 * pa;
                    g += p[1] as u64 * pa;
                    b += p[2] as u64 * pa;
                    a += pa;
                    n += 1;
                }
            }
            let px = if a == 0 {
                [0, 0, 0, 0]
            } else {
                [(r / a) as u8, (g / a) as u8, (b / a) as u8, (a / n) as u8]
            };
            out.set(x, y, px);
        }
    }
    out
}
