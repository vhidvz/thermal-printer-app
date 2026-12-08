//! ESC/POS bytes for a raster job.
//!
//! Only the commands every ESC/POS receipt printer understands are used: initialise (`ESC @`),
//! raster bit image (`GS v 0`), feed (`ESC d`), cut (`GS V`, function B) and the drawer kick
//! (`ESC p`). The image goes out in bands of at most [`MAX_BAND_ROWS`] rows, because many printers
//! cap one `GS v 0` command's height and some drop a taller one without a word.

use crate::raster::{Bitmap, RasterError};
use serde::{Deserialize, Serialize};

/// The tallest band sent in one `GS v 0` command.
pub const MAX_BAND_ROWS: u32 = 256;

/// How the paper is cut after the job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum Cut {
    /// Leaves a small bridge of paper, so the receipt does not fall: the usual choice.
    #[default]
    Partial,
    Full,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintOptions {
    pub cut: Cut,
    /// Opens the cash drawer wired to the printer, once per job, before the first copy.
    pub drawer: bool,
    /// How many times the receipt prints, 1–5.
    pub copies: u8,
    /// Lines fed after the image so the cut clears the last printed row.
    pub feed_lines: u8,
}

impl Default for PrintOptions {
    fn default() -> Self {
        PrintOptions {
            cut: Cut::Partial,
            drawer: false,
            copies: 1,
            feed_lines: 4,
        }
    }
}

pub const INIT: [u8; 2] = [0x1B, 0x40];
pub const DRAWER_KICK: [u8; 5] = [0x1B, 0x70, 0x00, 0x19, 0xFA];
pub const CUT_PARTIAL: [u8; 4] = [0x1D, 0x56, 0x42, 0x00];
pub const CUT_FULL: [u8; 4] = [0x1D, 0x56, 0x41, 0x00];

/// The bytes of a whole job: every copy, each initialised, banded, fed and cut.
pub fn job_bytes(bitmap: &Bitmap, opts: &PrintOptions) -> Vec<u8> {
    let mut out = Vec::with_capacity((bitmap.data.len() + 64) * usize::from(opts.copies.max(1)));
    for copy in 0..opts.copies.max(1) {
        out.extend_from_slice(&INIT);
        if opts.drawer && copy == 0 {
            out.extend_from_slice(&DRAWER_KICK);
        }
        let row = bitmap.bytes_per_row as usize;
        let mut first = 0;
        while first < bitmap.height {
            let rows = (bitmap.height - first).min(MAX_BAND_ROWS);
            let [xl, xh] = (bitmap.bytes_per_row as u16).to_le_bytes();
            let [yl, yh] = (rows as u16).to_le_bytes();
            out.extend_from_slice(&[0x1D, 0x76, 0x30, 0x00, xl, xh, yl, yh]);
            let start = first as usize * row;
            out.extend_from_slice(&bitmap.data[start..start + rows as usize * row]);
            first += rows;
        }
        out.extend_from_slice(&[0x1B, 0x64, opts.feed_lines]);
        match opts.cut {
            Cut::Partial => out.extend_from_slice(&CUT_PARTIAL),
            Cut::Full => out.extend_from_slice(&CUT_FULL),
            Cut::None => {}
        }
    }
    out
}

/// A drawn test page `width_dots` wide: a border, a ruler with a tick every 8 dots and a longer one
/// every 48, and a grey ramp dithered as a photo would be. It carries no text on purpose: text
/// needs a font and Persian shaping, which is the caller's job — the console prints its Persian
/// sample through the ordinary image path instead.
pub fn test_page(width_dots: u32) -> Result<Bitmap, RasterError> {
    if !(8..=2048).contains(&width_dots) {
        return Err(RasterError::Width(width_dots));
    }
    const RULER: u32 = 40;
    const RAMP: u32 = 96;
    let height = 8 + RULER + 16 + RAMP + 8;
    let mut page = Bitmap::blank(width_dots, height);

    // A two-dot border: every edge of the printable width shows, so a wrong width is visible.
    for x in 0..width_dots {
        for y in [0, 1, height - 2, height - 1] {
            page.set(x, y);
        }
    }
    for y in 0..height {
        for x in [0, 1, width_dots - 2, width_dots - 1] {
            page.set(x, y);
        }
    }

    // The ruler: a tick every 8 dots (one byte), a longer one every 48.
    for x in (0..width_dots).step_by(8) {
        let len = if x % 48 == 0 { RULER } else { RULER / 3 };
        for y in 8..8 + len {
            page.set(x, y);
        }
    }

    // A ramp from white to black, ordered-dithered with a 4 × 4 Bayer matrix so it needs no input.
    const BAYER: [[u32; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let top = 8 + RULER + 16;
    for y in top..top + RAMP {
        for x in 2..width_dots - 2 {
            let level = (x * 17) / width_dots; // 0..=16 across the width
            if level > BAYER[(y % 4) as usize][(x % 4) as usize] {
                page.set(x, y);
            }
        }
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bitmap(width: u32, height: u32) -> Bitmap {
        let mut b = Bitmap::blank(width, height);
        b.set(0, 0);
        b
    }

    /// Every `GS v 0` header in `bytes`: (bytes per row, rows).
    fn bands(bytes: &[u8]) -> Vec<(u16, u16)> {
        let mut out = Vec::new();
        let mut i = 0;
        while i + 8 <= bytes.len() {
            if bytes[i..i + 4] == [0x1D, 0x76, 0x30, 0x00] {
                let x = u16::from_le_bytes([bytes[i + 4], bytes[i + 5]]);
                let y = u16::from_le_bytes([bytes[i + 6], bytes[i + 7]]);
                out.push((x, y));
                i += 8 + usize::from(x) * usize::from(y);
            } else {
                i += 1;
            }
        }
        out
    }

    fn count(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    }

    #[test]
    fn starts_with_esc_at() {
        let bytes = job_bytes(&bitmap(8, 1), &PrintOptions::default());
        assert_eq!(bytes[..2], INIT);
    }

    #[test]
    fn a_600_row_bitmap_is_three_bands_of_256_256_and_88_rows() {
        let bytes = job_bytes(&bitmap(576, 600), &PrintOptions::default());
        assert_eq!(bands(&bytes), vec![(72, 256), (72, 256), (72, 88)]);
    }

    #[test]
    fn band_sizes_encode_little_endian() {
        let bytes = job_bytes(&bitmap(576, 300), &PrintOptions::default());
        let at = bytes
            .windows(4)
            .position(|w| w == [0x1D, 0x76, 0x30, 0x00])
            .unwrap();
        // 72 bytes per row = 0x48 0x00; 256 rows = 0x00 0x01.
        assert_eq!(bytes[at + 4..at + 8], [0x48, 0x00, 0x00, 0x01]);
    }

    #[test]
    fn band_data_is_the_bitmap_rows_in_order() {
        let mut b = Bitmap::blank(8, 300);
        b.set(0, 299);
        let bytes = job_bytes(&b, &PrintOptions::default());
        let second = bytes
            .windows(8)
            .position(|w| w == [0x1D, 0x76, 0x30, 0x00, 0x01, 0x00, 0x2C, 0x00])
            .unwrap();
        // The second band holds rows 256..300; its last byte is row 299 with the leftmost dot set.
        assert_eq!(bytes[second + 8 + 43], 0x80);
    }

    #[test]
    fn partial_cut_is_gs_v_66_0_after_the_feed() {
        let bytes = job_bytes(
            &bitmap(8, 1),
            &PrintOptions {
                feed_lines: 4,
                ..PrintOptions::default()
            },
        );
        assert!(bytes.ends_with(&[0x1B, 0x64, 0x04, 0x1D, 0x56, 0x42, 0x00]));
    }

    #[test]
    fn full_cut_and_no_cut() {
        let full = job_bytes(
            &bitmap(8, 1),
            &PrintOptions {
                cut: Cut::Full,
                ..PrintOptions::default()
            },
        );
        assert!(full.ends_with(&CUT_FULL));
        let none = job_bytes(
            &bitmap(8, 1),
            &PrintOptions {
                cut: Cut::None,
                ..PrintOptions::default()
            },
        );
        assert_eq!(count(&none, &[0x1D, 0x56]), 0);
    }

    #[test]
    fn drawer_kick_comes_once_before_the_image() {
        let bytes = job_bytes(
            &bitmap(8, 1),
            &PrintOptions {
                drawer: true,
                copies: 2,
                ..PrintOptions::default()
            },
        );
        assert_eq!(count(&bytes, &DRAWER_KICK), 1);
        let kick = bytes.windows(5).position(|w| w == DRAWER_KICK).unwrap();
        let image = bytes
            .windows(4)
            .position(|w| w == [0x1D, 0x76, 0x30, 0x00])
            .unwrap();
        assert!(kick < image);
    }

    #[test]
    fn copies_repeat_the_whole_receipt() {
        let bytes = job_bytes(
            &bitmap(8, 1),
            &PrintOptions {
                copies: 3,
                ..PrintOptions::default()
            },
        );
        assert_eq!(bands(&bytes).len(), 3);
        assert_eq!(count(&bytes, &CUT_PARTIAL), 3);
        assert_eq!(count(&bytes, &INIT), 3);
    }

    #[test]
    fn the_test_page_is_the_paper_width_with_a_border() {
        let page = test_page(384).unwrap();
        assert_eq!(page.width, 384);
        assert!(page.height > 64);
        assert!(page.get(0, 0) && page.get(383, 0) && page.get(0, page.height - 1));
    }
}
