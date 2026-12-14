use crate::error::PngError;
use crate::types::ColorType;

/// Parsed fields of a PNG `IHDR` image header chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub width: u32,
    pub height: u32,
    pub bit_depth: u8,
    pub color_type: ColorType,
}

impl Header {
    /// Parses and validates a 13-byte `IHDR` chunk payload.
    pub fn parse_ihdr(data: &[u8]) -> Result<Self, PngError> {
        if data.len() != 13 {
            return Err(PngError::InvalidChunk("IHDR must be 13 bytes"));
        }

        let width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        let height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
        if width == 0 || height == 0 {
            return Err(PngError::InvalidChunk("image dimensions must be non-zero"));
        }
        if width > 0x7FFF_FFFF || height > 0x7FFF_FFFF {
            return Err(PngError::InvalidChunk("image dimensions exceed 2^31 - 1"));
        }

        let bit_depth = data[8];
        let color_type = ColorType::from_byte(data[9])
            .ok_or(PngError::InvalidChunk("unknown IHDR color type"))?;
        if !color_type.allowed_bit_depths().contains(&bit_depth) {
            return Err(PngError::InvalidChunk(
                "invalid bit depth for IHDR color type",
            ));
        }

        if data[10] != 0 {
            return Err(PngError::InvalidChunk("unsupported compression method"));
        }
        if data[11] != 0 {
            return Err(PngError::InvalidChunk("unsupported filter method"));
        }
        match data[12] {
            0 => {}
            1 => {
                return Err(PngError::Unsupported(
                    "interlaced PNG (Adam7) is not supported",
                ));
            }
            _ => return Err(PngError::InvalidChunk("invalid interlace method")),
        }

        Ok(Self {
            width,
            height,
            bit_depth,
            color_type,
        })
    }

    /// Total number of bits per pixel across all channels.
    pub fn bits_per_pixel(&self) -> usize {
        self.color_type.channels() * usize::from(self.bit_depth)
    }

    /// Filter step size in bytes (at least 1 byte for sub-byte pixel formats).
    pub fn bytes_per_pixel(&self) -> usize {
        (self.bits_per_pixel() / 8).max(1)
    }

    /// Number of bytes per unfiltered scanline (excluding the 1-byte filter prefix).
    pub fn stride(&self) -> usize {
        (self.width as usize)
            .saturating_mul(self.bits_per_pixel())
            .div_ceil(8)
    }

    /// Checked total byte length of the decompressed filtered image buffer:
    /// `height * (stride + 1)`.
    pub(crate) fn checked_raw_len(&self) -> Option<usize> {
        let row_bits = (self.width as usize).checked_mul(self.bits_per_pixel())?;
        let stride = row_bits.div_ceil(8);
        let filtered_row = stride.checked_add(1)?;
        filtered_row.checked_mul(self.height as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ihdr(w: u32, h: u32, bd: u8, ct: u8, comp: u8, filt: u8, interlace: u8) -> [u8; 13] {
        let mut buf = [0u8; 13];
        buf[0..4].copy_from_slice(&w.to_be_bytes());
        buf[4..8].copy_from_slice(&h.to_be_bytes());
        buf[8] = bd;
        buf[9] = ct;
        buf[10] = comp;
        buf[11] = filt;
        buf[12] = interlace;
        buf
    }

    #[test]
    fn valid_headers_and_metrics() {
        let rgb = Header::parse_ihdr(&make_ihdr(80, 93, 8, 2, 0, 0, 0)).unwrap();
        assert_eq!(rgb.bytes_per_pixel(), 3);
        assert_eq!(rgb.stride(), 240);

        let bw = Header::parse_ihdr(&make_ihdr(80, 93, 1, 3, 0, 0, 0)).unwrap();
        assert_eq!(bw.bytes_per_pixel(), 1);
        assert_eq!(bw.stride(), 10);

        let odd_4bit = Header::parse_ihdr(&make_ihdr(5, 3, 4, 3, 0, 0, 0)).unwrap();
        assert_eq!(odd_4bit.bytes_per_pixel(), 1);
        assert_eq!(odd_4bit.stride(), 3);

        let rgba16 = Header::parse_ihdr(&make_ihdr(4, 3, 16, 6, 0, 0, 0)).unwrap();
        assert_eq!(rgba16.bytes_per_pixel(), 8);
        assert_eq!(rgba16.stride(), 32);
    }

    #[test]
    fn rejects_invalid_and_interlaced_headers() {
        // Wrong length
        assert!(matches!(
            Header::parse_ihdr(&[0; 12]),
            Err(PngError::InvalidChunk(_))
        ));
        // Zero dimension
        assert!(matches!(
            Header::parse_ihdr(&make_ihdr(0, 10, 8, 0, 0, 0, 0)),
            Err(PngError::InvalidChunk(_))
        ));
        // Invalid bit depth for RGB
        assert!(matches!(
            Header::parse_ihdr(&make_ihdr(10, 10, 4, 2, 0, 0, 0)),
            Err(PngError::InvalidChunk(_))
        ));
        // Invalid bit depth for Palette (16-bit not allowed)
        assert!(matches!(
            Header::parse_ihdr(&make_ihdr(10, 10, 16, 3, 0, 0, 0)),
            Err(PngError::InvalidChunk(_))
        ));
        // Interlaced (Adam7)
        assert!(matches!(
            Header::parse_ihdr(&make_ihdr(10, 10, 8, 2, 0, 0, 1)),
            Err(PngError::Unsupported(_))
        ));
    }
}
