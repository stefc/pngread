use crate::error::PngError;
use crate::header::Header;

/// PNG Paeth predictor: chooses whichever of `a` (left), `b` (above), or `c` (upper-left)
/// is closest to `a + b - c`, breaking ties in order `a`, `b`, `c`.
pub fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = i32::from(a);
    let b = i32::from(b);
    let c = i32::from(c);
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Reverses PNG scanline filtering on decompressed `IDAT` data.
pub fn unfilter(raw: &[u8], header: &Header) -> Result<Vec<u8>, PngError> {
    let expected_len = header
        .checked_raw_len()
        .ok_or(PngError::InvalidChunk("image dimensions overflow"))?;
    if raw.len() != expected_len {
        return Err(PngError::InvalidChunk(
            "decompressed data size does not match IHDR dimensions",
        ));
    }

    let stride = header.stride();
    let height = header.height as usize;
    let bpp = header.bytes_per_pixel();
    let mut out = vec![0u8; height * stride];

    for y in 0..height {
        let row_in = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        let filter_type = row_in[0];
        let src = &row_in[1..];

        let (before, rest) = out.split_at_mut(y * stride);
        let prev_row = if y == 0 {
            None
        } else {
            Some(&before[(y - 1) * stride..])
        };
        let cur_row = &mut rest[..stride];

        unfilter_row(filter_type, src, prev_row, cur_row, bpp)?;
    }

    Ok(out)
}

fn unfilter_row(
    filter_type: u8,
    src: &[u8],
    prev_row: Option<&[u8]>,
    cur_row: &mut [u8],
    bpp: usize,
) -> Result<(), PngError> {
    match filter_type {
        0 => cur_row.copy_from_slice(src),
        1 => {
            for i in 0..src.len() {
                let left = if i >= bpp { cur_row[i - bpp] } else { 0 };
                cur_row[i] = src[i].wrapping_add(left);
            }
        }
        2 => {
            for i in 0..src.len() {
                let up = prev_row.map_or(0, |r| r[i]);
                cur_row[i] = src[i].wrapping_add(up);
            }
        }
        3 => {
            for i in 0..src.len() {
                let left = if i >= bpp { cur_row[i - bpp] } else { 0 };
                let up = prev_row.map_or(0, |r| r[i]);
                let avg = ((u16::from(left) + u16::from(up)) / 2) as u8;
                cur_row[i] = src[i].wrapping_add(avg);
            }
        }
        4 => {
            for i in 0..src.len() {
                let left = if i >= bpp { cur_row[i - bpp] } else { 0 };
                let up = prev_row.map_or(0, |r| r[i]);
                let up_left = if i >= bpp {
                    prev_row.map_or(0, |r| r[i - bpp])
                } else {
                    0
                };
                let pred = paeth_predictor(left, up, up_left);
                cur_row[i] = src[i].wrapping_add(pred);
            }
        }
        _ => return Err(PngError::InvalidChunk("invalid scanline filter type")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ColorType;

    #[test]
    fn paeth_cases() {
        assert_eq!(paeth_predictor(10, 20, 15), 15); // p=15 -> pc=0 -> c
        assert_eq!(paeth_predictor(10, 10, 20), 10); // p=0, pa=10, pb=10, pc=20 -> tie goes to a
        assert_eq!(paeth_predictor(10, 20, 5), 20); // p=25 -> closest to 20
        assert_eq!(paeth_predictor(100, 100, 100), 100);
        assert_eq!(paeth_predictor(0, 0, 255), 0);
    }

    #[test]
    fn unfilter_all_five_filters() {
        // 2x5 RGB image (stride = 6, bpp = 3)
        let header = Header {
            width: 2,
            height: 5,
            bit_depth: 8,
            color_type: ColorType::Rgb,
        };
        let expected_rows: [[u8; 6]; 5] = [
            [10, 20, 30, 40, 50, 60],
            [15, 25, 35, 55, 75, 95],
            [25, 35, 45, 65, 85, 105],
            [30, 40, 50, 70, 90, 110],
            [31, 41, 51, 71, 91, 111],
        ];

        // Encode with filters 0, 1, 2, 3, 4 on rows 0..5 respectively.
        let mut raw = Vec::new();
        for (y, row) in expected_rows.iter().enumerate() {
            raw.push(y as u8);
            for i in 0..6 {
                let left = if i >= 3 { row[i - 3] } else { 0 };
                let up = if y > 0 { expected_rows[y - 1][i] } else { 0 };
                let up_left = if y > 0 && i >= 3 {
                    expected_rows[y - 1][i - 3]
                } else {
                    0
                };
                let pred = match y {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                    4 => paeth_predictor(left, up, up_left),
                    _ => unreachable!(),
                };
                raw.push(row[i].wrapping_sub(pred));
            }
        }

        let decoded = unfilter(&raw, &header).unwrap();
        let flat: Vec<u8> = expected_rows.iter().flatten().copied().collect();
        assert_eq!(decoded, flat);
    }

    #[test]
    fn rejects_wrong_raw_length_or_filter() {
        let header = Header {
            width: 2,
            height: 2,
            bit_depth: 8,
            color_type: ColorType::Gray,
        };
        assert!(matches!(
            unfilter(&[0, 1, 2], &header),
            Err(PngError::InvalidChunk(_))
        ));
        assert!(matches!(
            unfilter(&[5, 0, 0, 0, 0, 0], &header),
            Err(PngError::InvalidChunk(_))
        ));
    }
}
