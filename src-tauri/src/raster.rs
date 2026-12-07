//! PNG in, 1-bit rows out.
//!
//! The caller (a web page) renders the receipt itself, so Persian shaping, fonts and layout are
//! exactly what the browser drew; this module only turns those pixels into the dots a thermal head
//! prints. A set bit is a black dot, most significant bit first, which is the order ESC/POS raster
//! commands expect.

use serde::{Deserialize, Serialize};

/// The tallest image accepted, in dots: about 2.5 m of paper at 203 dpi. A taller one is a mistake
/// on the caller's side, and printing it would empty a roll.
pub const MAX_HEIGHT: u32 = 20_000;

/// How grey becomes black or white.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// A fixed threshold: crisp text and lines, which is what a receipt is.
    #[default]
    Text,
    /// Floyd–Steinberg error diffusion: greys survive as dot density, for logos and photos.
    Photo,
}

/// A 1-bit image. `data` holds `height` rows of `bytes_per_row` bytes; bit 7 of a byte is its
/// leftmost dot, and a set bit prints black.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: u32,
    pub data: Vec<u8>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum RasterError {
    #[error("the image could not be read as a PNG: {0}")]
    Decode(String),
    #[error("the image is empty")]
    Empty,
    #[error("the paper width must be between 8 and 2048 dots, not {0}")]
    Width(u32),
    #[error("the image is {0} dots tall after scaling; the limit is {MAX_HEIGHT}")]
    TooTall(u32),
}

impl Bitmap {
    /// A white bitmap of the given size.
    pub fn blank(width: u32, height: u32) -> Self {
        let bytes_per_row = width.div_ceil(8);
        Bitmap {
            width,
            height,
            bytes_per_row,
            data: vec![0; (bytes_per_row * height) as usize],
        }
    }

    /// Whether the dot at (`x`, `y`) prints black.
    pub fn get(&self, x: u32, y: u32) -> bool {
        let byte = self.data[(y * self.bytes_per_row + x / 8) as usize];
        byte & (0x80 >> (x % 8)) != 0
    }

    /// Marks the dot at (`x`, `y`) black.
    pub fn set(&mut self, x: u32, y: u32) {
        self.data[(y * self.bytes_per_row + x / 8) as usize] |= 0x80 >> (x % 8);
    }

    /// How many dots print black — used by tests and by the job log.
    pub fn black_dots(&self) -> u64 {
        self.data.iter().map(|b| u64::from(b.count_ones())).sum()
    }

    /// A greyscale PNG of what would print, for the sandbox transport's preview.
    pub fn to_png(&self) -> Vec<u8> {
        let img = image::GrayImage::from_fn(self.width, self.height, |x, y| {
            image::Luma([if self.get(x, y) { 0 } else { 255 }])
        });
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Png)
            .expect("encoding a greyscale PNG in memory cannot fail");
        out.into_inner()
    }
}

/// Turns `png` into a bitmap exactly `width_dots` wide.
///
/// Transparent pixels are composited on white (paper), never read as black. A wider image is
/// scaled down keeping its aspect ratio; a narrower one keeps its size and is centred on the paper.
/// `threshold` is the grey level below which a dot prints black (`Text`), and the decision point
/// of the error diffusion (`Photo`).
pub fn rasterize(
    png: &[u8],
    width_dots: u32,
    mode: Mode,
    threshold: u8,
) -> Result<Bitmap, RasterError> {
    if !(8..=2048).contains(&width_dots) {
        return Err(RasterError::Width(width_dots));
    }
    let decoded = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| RasterError::Decode(e.to_string()))?
        .to_rgba8();
    if decoded.width() == 0 || decoded.height() == 0 {
        return Err(RasterError::Empty);
    }

    let grey = on_white(&decoded);
    let grey = if grey.width() > width_dots {
        // Rounded, never floored: a 1152 × 201 image scaled by half is 101 rows, not 100.
        let height = ((u64::from(grey.height()) * u64::from(width_dots)
            + u64::from(grey.width()) / 2)
            / u64::from(grey.width()))
        .max(1) as u32;
        if height > MAX_HEIGHT {
            return Err(RasterError::TooTall(height));
        }
        image::imageops::resize(
            &grey,
            width_dots,
            height,
            image::imageops::FilterType::Triangle,
        )
    } else {
        grey
    };
    if grey.height() > MAX_HEIGHT {
        return Err(RasterError::TooTall(grey.height()));
    }

    let offset = (width_dots - grey.width()) / 2;
    let mut bitmap = Bitmap::blank(width_dots, grey.height());
    match mode {
        Mode::Text => {
            for (x, y, px) in grey.enumerate_pixels() {
                if px.0[0] < threshold {
                    bitmap.set(x + offset, y);
                }
            }
        }
        Mode::Photo => dither(&grey, threshold, offset, &mut bitmap),
    }
    Ok(bitmap)
}

/// Luminance (Rec. 601) of every pixel, with its alpha composited on white paper.
fn on_white(img: &image::RgbaImage) -> image::GrayImage {
    image::GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0;
        let lum = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
        let a = u32::from(a);
        image::Luma([((lum * a + 255 * (255 - a)) / 255) as u8])
    })
}

/// Floyd–Steinberg error diffusion into `bitmap`, shifted right by `offset`.
fn dither(grey: &image::GrayImage, threshold: u8, offset: u32, bitmap: &mut Bitmap) {
    let (w, h) = (grey.width() as usize, grey.height() as usize);
    let mut buf: Vec<f32> = grey.as_raw().iter().map(|&v| f32::from(v)).collect();
    let cut = f32::from(threshold);
    for y in 0..h {
        for x in 0..w {
            let old = buf[y * w + x];
            let black = old < cut;
            if black {
                bitmap.set(x as u32 + offset, y as u32);
            }
            let err = old - if black { 0.0 } else { 255.0 };
            let mut spread = |dx: isize, dy: usize, weight: f32| {
                let nx = x as isize + dx;
                if nx >= 0 && (nx as usize) < w && y + dy < h {
                    buf[(y + dy) * w + nx as usize] += err * weight;
                }
            };
            spread(1, 0, 7.0 / 16.0);
            spread(-1, 1, 3.0 / 16.0);
            spread(0, 1, 5.0 / 16.0);
            spread(1, 1, 1.0 / 16.0);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    pub(crate) fn png(img: &RgbaImage) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).expect("encode");
        out.into_inner()
    }

    fn solid(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
        png(&RgbaImage::from_pixel(w, h, Rgba(px)))
    }

    #[test]
    fn composites_alpha_on_white() {
        // Fully transparent black must print nothing: it is paper, not ink.
        let bitmap = rasterize(&solid(16, 4, [0, 0, 0, 0]), 16, Mode::Text, 160).unwrap();
        assert_eq!(bitmap.black_dots(), 0);
    }

    #[test]
    fn opaque_black_prints_every_dot() {
        let bitmap = rasterize(&solid(16, 4, [0, 0, 0, 255]), 16, Mode::Text, 160).unwrap();
        assert_eq!(bitmap.black_dots(), 16 * 4);
    }

    #[test]
    fn scales_a_wider_image_to_the_width_keeping_aspect() {
        let bitmap = rasterize(&solid(1152, 200, [0, 0, 0, 255]), 576, Mode::Text, 160).unwrap();
        assert_eq!((bitmap.width, bitmap.height), (576, 100));
        assert_eq!(bitmap.bytes_per_row, 72);
        assert_eq!(bitmap.data.len(), 72 * 100);
    }

    #[test]
    fn centres_a_narrower_image_on_the_paper() {
        let bitmap = rasterize(&solid(100, 2, [0, 0, 0, 255]), 384, Mode::Text, 160).unwrap();
        assert_eq!(
            (bitmap.width, bitmap.height, bitmap.bytes_per_row),
            (384, 2, 48)
        );
        // (384 - 100) / 2 = 142 white dots on the left, then 100 black ones.
        assert!(!bitmap.get(141, 0));
        assert!(bitmap.get(142, 0));
        assert!(bitmap.get(241, 0));
        assert!(!bitmap.get(242, 0));
        assert_eq!(bitmap.black_dots(), 200);
    }

    #[test]
    fn threshold_maps_159_to_black_and_161_to_white_at_160() {
        let dark = rasterize(&solid(8, 1, [159, 159, 159, 255]), 8, Mode::Text, 160).unwrap();
        let light = rasterize(&solid(8, 1, [161, 161, 161, 255]), 8, Mode::Text, 160).unwrap();
        assert_eq!(dark.black_dots(), 8);
        assert_eq!(light.black_dots(), 0);
    }

    #[test]
    fn photo_mode_dithers_a_half_grey_to_about_half_the_dots() {
        let bitmap = rasterize(&solid(64, 64, [128, 128, 128, 255]), 64, Mode::Photo, 128).unwrap();
        let share = bitmap.black_dots() as f64 / (64.0 * 64.0);
        assert!((0.4..=0.6).contains(&share), "black share {share}");
    }

    #[test]
    fn bits_are_most_significant_first() {
        // One black column at x = 0: the first byte of each row is 0b1000_0000.
        let mut img = RgbaImage::from_pixel(8, 1, Rgba([255, 255, 255, 255]));
        img.put_pixel(0, 0, Rgba([0, 0, 0, 255]));
        let bitmap = rasterize(&png(&img), 8, Mode::Text, 160).unwrap();
        assert_eq!(bitmap.data, vec![0b1000_0000]);
    }

    #[test]
    fn refuses_a_height_above_the_limit() {
        let err = rasterize(
            &solid(8, MAX_HEIGHT + 1, [255, 255, 255, 255]),
            8,
            Mode::Text,
            160,
        )
        .unwrap_err();
        assert_eq!(err, RasterError::TooTall(MAX_HEIGHT + 1));
    }

    #[test]
    fn refuses_bytes_that_are_not_an_image() {
        assert!(matches!(
            rasterize(b"not a png", 384, Mode::Text, 160),
            Err(RasterError::Decode(_))
        ));
    }

    #[test]
    fn refuses_a_width_out_of_range() {
        assert_eq!(
            rasterize(&solid(8, 1, [0, 0, 0, 255]), 4, Mode::Text, 160).unwrap_err(),
            RasterError::Width(4)
        );
    }

    #[test]
    fn preview_is_a_png_of_the_same_size() {
        let bitmap = rasterize(&solid(16, 3, [0, 0, 0, 255]), 16, Mode::Text, 160).unwrap();
        let back = image::load_from_memory(&bitmap.to_png()).unwrap();
        assert_eq!((back.width(), back.height()), (16, 3));
    }
}
