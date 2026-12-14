use crate::header::Header;
use crate::types::{ColorType, PngTime, RenderingIntent, Transparency};

/// Decoded PNG image containing header, optional metadata, and unfiltered packed scanlines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub header: Header,
    pub palette: Option<Vec<[u8; 3]>>,
    pub transparency: Option<Transparency>,
    pub srgb: Option<RenderingIntent>,
    pub time: Option<PngTime>,
    /// Unfiltered pixel data packed row-by-row without filter bytes.
    /// 16-bit samples remain in big-endian byte order as stored in PNG.
    pub data: Vec<u8>,
}

impl Image {
    pub fn width(&self) -> u32 {
        self.header.width
    }

    pub fn height(&self) -> u32 {
        self.header.height
    }

    pub fn bit_depth(&self) -> u8 {
        self.header.bit_depth
    }

    pub fn color_type(&self) -> ColorType {
        self.header.color_type
    }

    pub fn stride(&self) -> usize {
        self.header.stride()
    }

    pub fn bytes_per_pixel(&self) -> usize {
        self.header.bytes_per_pixel()
    }

    /// Expands the image into packed 8-bit RGBA pixels (`width * height * 4` bytes).
    pub fn to_rgba8(&self) -> Vec<u8> {
        let len = (self.width() as usize) * (self.height() as usize) * 4;
        let mut out = Vec::with_capacity(len);
        self.for_each_rgba16(|[r, g, b, a]| {
            out.push((r >> 8) as u8);
            out.push((g >> 8) as u8);
            out.push((b >> 8) as u8);
            out.push((a >> 8) as u8);
        });
        out
    }

    /// Expands the image into packed 16-bit RGBA pixels (`width * height * 4` `u16`s),
    /// preserving full 16-bit sample precision.
    pub fn to_rgba16(&self) -> Vec<u16> {
        let len = (self.width() as usize) * (self.height() as usize) * 4;
        let mut out = Vec::with_capacity(len);
        self.for_each_rgba16(|px| {
            out.extend_from_slice(&px);
        });
        out
    }

    fn for_each_rgba16(&self, mut emit: impl FnMut([u16; 4])) {
        let width = self.width() as usize;
        let height = self.height() as usize;
        let stride = self.stride();
        let depth = self.bit_depth();

        for y in 0..height {
            let row = &self.data[y * stride..(y + 1) * stride];
            match self.color_type() {
                ColorType::Gray => {
                    for x in 0..width {
                        let raw = read_gray_sample(row, x, depth);
                        let transparent = matches!(
                            self.transparency,
                            Some(Transparency::Gray(key)) if key == raw
                        );
                        let g16 = scale_sample_to_u16(raw, depth);
                        let a16 = if transparent { 0 } else { u16::MAX };
                        emit([g16, g16, g16, a16]);
                    }
                }
                ColorType::Rgb => {
                    for x in 0..width {
                        let (r, g, b) = if depth == 16 {
                            let i = x * 6;
                            (
                                u16::from_be_bytes([row[i], row[i + 1]]),
                                u16::from_be_bytes([row[i + 2], row[i + 3]]),
                                u16::from_be_bytes([row[i + 4], row[i + 5]]),
                            )
                        } else {
                            let i = x * 3;
                            (u16::from(row[i]), u16::from(row[i + 1]), u16::from(row[i + 2]))
                        };
                        let transparent = matches!(
                            self.transparency,
                            Some(Transparency::Rgb(kr, kg, kb)) if (kr, kg, kb) == (r, g, b)
                        );
                        let a16 = if transparent { 0 } else { u16::MAX };
                        emit([
                            scale_sample_to_u16(r, depth),
                            scale_sample_to_u16(g, depth),
                            scale_sample_to_u16(b, depth),
                            a16,
                        ]);
                    }
                }
                ColorType::Palette => {
                    let palette = self.palette.as_deref().unwrap_or(&[]);
                    let alphas = match &self.transparency {
                        Some(Transparency::Palette(a)) => a.as_slice(),
                        _ => &[],
                    };
                    for x in 0..width {
                        let idx = usize::from(unpack_sub_byte(row, x, depth));
                        let [r, g, b] = palette.get(idx).copied().unwrap_or([0, 0, 0]);
                        let a = alphas.get(idx).copied().unwrap_or(255);
                        emit([
                            u16::from(r) * 257,
                            u16::from(g) * 257,
                            u16::from(b) * 257,
                            u16::from(a) * 257,
                        ]);
                    }
                }
                ColorType::GrayAlpha => {
                    for x in 0..width {
                        let (g16, a16) = if depth == 16 {
                            let i = x * 4;
                            (
                                u16::from_be_bytes([row[i], row[i + 1]]),
                                u16::from_be_bytes([row[i + 2], row[i + 3]]),
                            )
                        } else {
                            let i = x * 2;
                            (u16::from(row[i]) * 257, u16::from(row[i + 1]) * 257)
                        };
                        emit([g16, g16, g16, a16]);
                    }
                }
                ColorType::Rgba => {
                    for x in 0..width {
                        let px = if depth == 16 {
                            let i = x * 8;
                            [
                                u16::from_be_bytes([row[i], row[i + 1]]),
                                u16::from_be_bytes([row[i + 2], row[i + 3]]),
                                u16::from_be_bytes([row[i + 4], row[i + 5]]),
                                u16::from_be_bytes([row[i + 6], row[i + 7]]),
                            ]
                        } else {
                            let i = x * 4;
                            [
                                u16::from(row[i]) * 257,
                                u16::from(row[i + 1]) * 257,
                                u16::from(row[i + 2]) * 257,
                                u16::from(row[i + 3]) * 257,
                            ]
                        };
                        emit(px);
                    }
                }
            }
        }
    }
}

fn unpack_sub_byte(row: &[u8], x: usize, bit_depth: u8) -> u8 {
    match bit_depth {
        8 => row[x],
        4 => {
            let byte = row[x / 2];
            if x.is_multiple_of(2) {
                byte >> 4
            } else {
                byte & 0x0F
            }
        }
        2 => {
            let byte = row[x / 4];
            let shift = 6 - (x % 4) * 2;
            (byte >> shift) & 0x03
        }
        1 => {
            let byte = row[x / 8];
            let shift = 7 - (x % 8);
            (byte >> shift) & 0x01
        }
        _ => unreachable!("unsupported sub-byte bit depth {bit_depth}"),
    }
}

fn read_gray_sample(row: &[u8], x: usize, bit_depth: u8) -> u16 {
    if bit_depth == 16 {
        let i = x * 2;
        u16::from_be_bytes([row[i], row[i + 1]])
    } else {
        u16::from(unpack_sub_byte(row, x, bit_depth))
    }
}

fn scale_sample_to_u16(val: u16, bit_depth: u8) -> u16 {
    match bit_depth {
        1 => val * 0xFFFF,
        2 => val * 0x5555,
        4 => val * 0x1111,
        8 => val * 257,
        16 => val,
        _ => unreachable!("unsupported bit depth {bit_depth}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crc32::crc32;
    use crate::decode;

    fn make_chunk(ty: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + data.len());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(ty);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc32(ty, data).to_be_bytes());
        out
    }

    fn adler32(data: &[u8]) -> u32 {
        let mut a = 1u32;
        let mut b = 0u32;
        for &byte in data {
            a = (a + u32::from(byte)) % 65521;
            b = (b + a) % 65521;
        }
        (b << 16) | a
    }

    /// Wraps raw scanlines in an uncompressed (stored) zlib stream so unit tests need no encoder.
    fn zlib_stored(raw: &[u8]) -> Vec<u8> {
        assert!(raw.len() <= u16::MAX as usize);
        let len = raw.len() as u16;
        let nlen = !len;
        let mut z = vec![0x78, 0x01, 0x01]; // zlib CMF/FLG + BFINAL=1, BTYPE=00
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&nlen.to_le_bytes());
        z.extend_from_slice(raw);
        z.extend_from_slice(&adler32(raw).to_be_bytes());
        z
    }

    fn build_png(
        width: u32,
        height: u32,
        bit_depth: u8,
        color_type: ColorType,
        extra_chunks: &[(&[u8; 4], &[u8])],
        scanlines: &[u8],
    ) -> Vec<u8> {
        let mut png = crate::PNG_SIGNATURE.to_vec();
        let mut ihdr = [0u8; 13];
        ihdr[0..4].copy_from_slice(&width.to_be_bytes());
        ihdr[4..8].copy_from_slice(&height.to_be_bytes());
        ihdr[8] = bit_depth;
        ihdr[9] = color_type as u8;
        png.extend_from_slice(&make_chunk(b"IHDR", &ihdr));
        for (ty, data) in extra_chunks {
            png.extend_from_slice(&make_chunk(ty, data));
        }
        png.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(scanlines)));
        png.extend_from_slice(&make_chunk(b"IEND", &[]));
        png
    }

    #[test]
    fn sub_byte_gray_and_trns() {
        // 3x1 2-bit gray: values [0, 2, 3] packed into 0b00_10_11_00 = 0x2C
        // tRNS key = 2 -> second pixel should be transparent
        let png = build_png(
            3,
            1,
            2,
            ColorType::Gray,
            &[(b"tRNS", &2u16.to_be_bytes())],
            &[0, 0x2C],
        );
        let img = decode(&png).unwrap();
        assert_eq!(
            img.to_rgba8(),
            vec![0, 0, 0, 255, 170, 170, 170, 0, 255, 255, 255, 255]
        );
        assert_eq!(
            img.to_rgba16(),
            vec![0, 0, 0, 0xFFFF, 0xAAAA, 0xAAAA, 0xAAAA, 0, 0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF]
        );
    }

    #[test]
    fn palette_and_trns() {
        // 2x1 4-bit palette: indices [0, 1] -> 0x01
        let plte = [10, 20, 30, 40, 50, 60];
        let trns = [128];
        let png = build_png(
            2,
            1,
            4,
            ColorType::Palette,
            &[(b"PLTE", &plte), (b"tRNS", &trns)],
            &[0, 0x01],
        );
        let img = decode(&png).unwrap();
        assert_eq!(img.to_rgba8(), vec![10, 20, 30, 128, 40, 50, 60, 255]);
    }

    #[test]
    fn rgb8_gray_alpha_and_rgba16() {
        let rgb_png = build_png(
            2,
            1,
            8,
            ColorType::Rgb,
            &[(b"tRNS", &[0, 1, 0, 2, 0, 3])],
            &[0, 1, 2, 3, 4, 5, 6],
        );
        assert_eq!(
            decode(&rgb_png).unwrap().to_rgba8(),
            vec![1, 2, 3, 0, 4, 5, 6, 255]
        );

        let ga_png = build_png(1, 1, 8, ColorType::GrayAlpha, &[], &[0, 99, 200]);
        assert_eq!(decode(&ga_png).unwrap().to_rgba8(), vec![99, 99, 99, 200]);

        let rgba16_png = build_png(
            1,
            1,
            16,
            ColorType::Rgba,
            &[],
            &[0, 0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC, 0xDE, 0xF0],
        );
        let img16 = decode(&rgba16_png).unwrap();
        assert_eq!(img16.to_rgba16(), vec![0x1234, 0x5678, 0x9ABC, 0xDEF0]);
        assert_eq!(img16.to_rgba8(), vec![0x12, 0x56, 0x9A, 0xDE]);
    }
}
