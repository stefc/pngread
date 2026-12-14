/// Standard 8-byte PNG file signature.
pub const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

pub(crate) const IHDR: [u8; 4] = *b"IHDR";
pub(crate) const PLTE: [u8; 4] = *b"PLTE";
pub(crate) const IDAT: [u8; 4] = *b"IDAT";
pub(crate) const IEND: [u8; 4] = *b"IEND";
pub(crate) const TRNS: [u8; 4] = *b"tRNS";
pub(crate) const SRGB: [u8; 4] = *b"sRGB";
pub(crate) const TIME: [u8; 4] = *b"tIME";

/// PNG color types defined by the specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ColorType {
    Gray = 0,
    Rgb = 2,
    Palette = 3,
    GrayAlpha = 4,
    Rgba = 6,
}

impl ColorType {
    /// Converts a raw IHDR color-type byte into a `ColorType`.
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Gray),
            2 => Some(Self::Rgb),
            3 => Some(Self::Palette),
            4 => Some(Self::GrayAlpha),
            6 => Some(Self::Rgba),
            _ => None,
        }
    }

    /// Number of channels per pixel for this color type (1 for indexed palette).
    pub fn channels(self) -> usize {
        match self {
            Self::Gray | Self::Palette => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    /// Valid bit depths allowed by the PNG specification for this color type.
    pub fn allowed_bit_depths(self) -> &'static [u8] {
        match self {
            Self::Gray => &[1, 2, 4, 8, 16],
            Self::Palette => &[1, 2, 4, 8],
            Self::Rgb | Self::GrayAlpha | Self::Rgba => &[8, 16],
        }
    }
}

/// Rendering intent stored in an `sRGB` chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RenderingIntent {
    Perceptual = 0,
    RelativeColorimetric = 1,
    Saturation = 2,
    AbsoluteColorimetric = 3,
}

impl RenderingIntent {
    /// Converts a raw `sRGB` chunk byte into a `RenderingIntent`.
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::Perceptual),
            1 => Some(Self::RelativeColorimetric),
            2 => Some(Self::Saturation),
            3 => Some(Self::AbsoluteColorimetric),
            _ => None,
        }
    }
}

/// Image last-modification timestamp from a `tIME` chunk (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Transparency information from a `tRNS` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transparency {
    /// Single transparent gray level (unscaled sample value).
    Gray(u16),
    /// Single transparent RGB key color (unscaled sample values).
    Rgb(u16, u16, u16),
    /// Per-palette-entry alpha values (0 = transparent, 255 = opaque).
    Palette(Vec<u8>),
}
