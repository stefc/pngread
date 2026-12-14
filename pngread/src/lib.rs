//! Simple read-only PNG decoder library using `std` plus `fdeflate`.

mod chunk;
mod crc32;
mod decoder;
mod error;
mod filter;
mod header;
mod image;
mod types;

use std::fs;
use std::io::Read;
use std::path::Path;

pub use decoder::{decode, read_header};
pub use error::PngError;
pub use header::Header;
pub use image::Image;
pub use types::{ColorType, PngTime, RenderingIntent, Transparency, PNG_SIGNATURE};

/// Reads and decodes a PNG stream from any [`std::io::Read`] source.
pub fn decode_reader<R: Read>(mut reader: R) -> Result<Image, PngError> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    decode(&bytes)
}

/// Opens and decodes a PNG file from disk.
pub fn read_file<P: AsRef<Path>>(path: P) -> Result<Image, PngError> {
    let bytes = fs::read(path)?;
    decode(&bytes)
}
