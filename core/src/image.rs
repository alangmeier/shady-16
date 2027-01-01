use std::sync::OnceLock;

use crate::parallel::for_each_band;

/// A linear-light RGB image. Values are nominally in `0.0..=1.0` but may exceed it mid-pipeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<[f32; 3]>,
}

impl Image {
    /// Creates an image from linear RGB pixels in row-major order.
    ///
    /// # Panics
    /// If `pixels.len() != width * height`.
    pub fn new(width: u32, height: u32, pixels: Vec<[f32; 3]>) -> Self {
        assert_eq!(
            pixels.len(),
            width as usize * height as usize,
            "pixel count does not match dimensions"
        );
        Self {
            width,
            height,
            pixels,
        }
    }

    /// Creates an image filled with one linear RGB value.
    pub fn filled(width: u32, height: u32, value: [f32; 3]) -> Self {
        Self::new(width, height, vec![value; width as usize * height as usize])
    }

    /// Decodes tightly packed 8-bit sRGB (`RGBRGB...`) into linear light.
    ///
    /// # Panics
    /// If `rgb.len() != width * height * 3`.
    pub fn from_srgb8(width: u32, height: u32, rgb: &[u8]) -> Self {
        assert_srgb8_len(width, height, rgb);
        let lut = decode_lut();
        let pixels = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .map(|&[r, g, b]| [lut[r as usize], lut[g as usize], lut[b as usize]])
            .collect();
        Self::new(width, height, pixels)
    }

    /// Encodes to tightly packed 8-bit sRGB, clamping out-of-range values.
    pub fn to_srgb8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len() * 3);
        for p in &self.pixels {
            out.push(encode_srgb8(p[0]));
            out.push(encode_srgb8(p[1]));
            out.push(encode_srgb8(p[2]));
        }
        out
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[[f32; 3]] {
        &self.pixels
    }

    /// Creates an image from `f(y, row)`, which sets every pixel of row `y`.
    pub(crate) fn from_rows(
        width: u32,
        height: u32,
        threads: usize,
        f: impl Fn(u32, &mut [[f32; 3]]) + Sync,
    ) -> Self {
        let row_len = width as usize;
        let len = row_len * height as usize;
        if threads <= 1 {
            // Threads need the whole buffer up front. One alone is faster without zeroing it first.
            let mut pixels = Vec::with_capacity(len);
            let mut row = vec![[0.0; 3]; row_len];
            for y in 0..height {
                f(y, &mut row);
                pixels.extend_from_slice(&row);
            }
            return Self::new(width, height, pixels);
        }
        let mut pixels = vec![[0.0; 3]; len];
        for_each_band(&mut pixels, row_len, threads, |first_row, band| {
            for (y, row) in (first_row as u32..).zip(band.chunks_exact_mut(row_len)) {
                f(y, row);
            }
        });
        Self::new(width, height, pixels)
    }

    /// Same as `clone`, on several threads.
    pub(crate) fn copy(&self, threads: usize) -> Self {
        if threads <= 1 {
            return self.clone();
        }
        let mut pixels = vec![[0.0; 3]; self.pixels.len()];
        let row_len = self.width as usize;
        for_each_band(&mut pixels, row_len, threads, |first_row, band| {
            let start = first_row * row_len;
            band.copy_from_slice(&self.pixels[start..start + band.len()]);
        });
        Self::new(self.width, self.height, pixels)
    }

    pub(crate) fn pixels_mut(&mut self) -> &mut [[f32; 3]] {
        &mut self.pixels
    }

    pub(crate) fn get(&self, x: u32, y: u32) -> [f32; 3] {
        self.pixels[y as usize * self.width as usize + x as usize]
    }
}

pub(crate) fn assert_srgb8_len(width: u32, height: u32, rgb: &[u8]) {
    assert_eq!(
        rgb.len(),
        width as usize * height as usize * 3,
        "byte count does not match dimensions"
    );
}

/// sRGB transfer function, linear -> encoded, for `v` in `0..=1`.
pub(crate) fn linear_to_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// sRGB transfer function, encoded -> linear, for `v` in `0..=1`.
pub(crate) fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

const ENCODE_LUT_SIZE: usize = 4096;

pub(crate) fn decode_lut() -> &'static [f32; 256] {
    static LUT: OnceLock<[f32; 256]> = OnceLock::new();
    LUT.get_or_init(|| std::array::from_fn(|i| srgb_to_linear(i as f32 / 255.0)))
}

fn encode_lut() -> &'static [f32] {
    static LUT: OnceLock<Vec<f32>> = OnceLock::new();
    LUT.get_or_init(|| {
        (0..=ENCODE_LUT_SIZE)
            .map(|i| linear_to_srgb(i as f32 / ENCODE_LUT_SIZE as f32) * 255.0)
            .collect()
    })
}

fn encode_srgb8(v: f32) -> u8 {
    if v.is_nan() || v <= 0.0 {
        return 0;
    }
    if v >= 1.0 {
        return 255;
    }
    // Linear interpolation in a fine LUT: exact to well under one code value, much faster than powf.
    let lut = encode_lut();
    let pos = v * ENCODE_LUT_SIZE as f32;
    let i = pos as usize;
    let frac = pos - i as f32;
    let value = lut[i] + (lut[i + 1] - lut[i]) * frac;
    (value + 0.5) as u8
}

/// Rec. 709 relative luminance of a linear RGB pixel.
pub(crate) fn luminance(p: [f32; 3]) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb8_round_trips_every_code_value() {
        let bytes: Vec<u8> = (0..=255u8).flat_map(|v| [v, v, v]).collect();
        let img = Image::from_srgb8(256, 1, &bytes);
        assert_eq!(img.to_srgb8(), bytes);
    }

    #[test]
    fn encoding_clamps_out_of_range_and_nan() {
        let img = Image::new(3, 1, vec![[-1.0, 2.0, f32::NAN]; 3]);
        assert_eq!(&img.to_srgb8()[..3], &[0, 255, 0]);
    }

    #[test]
    fn mid_grey_decodes_to_known_linear_value() {
        let img = Image::from_srgb8(1, 1, &[128, 128, 128]);
        assert!((img.pixels()[0][0] - 0.2158).abs() < 1e-3);
    }

    #[test]
    #[should_panic(expected = "does not match")]
    fn rejects_wrong_buffer_size() {
        Image::from_srgb8(2, 2, &[0; 5]);
    }
}
