use std::fmt;
use std::io;

/// Errors that can occur when decoding a PNG image.
#[derive(Debug)]
pub enum PngError {
    /// Underlying I/O failure.
    Io(io::Error),
    /// File does not start with the 8-byte PNG signature.
    InvalidSignature,
    /// Chunk CRC-32 checksum mismatch.
    Crc { chunk: [u8; 4] },
    /// Malformed chunk structure, invalid field value, or invalid chunk ordering.
    InvalidChunk(&'static str),
    /// Valid PNG feature that is intentionally not supported (e.g. Adam7 interlacing).
    Unsupported(&'static str),
    /// Failure while inflating compressed `IDAT` data.
    Decompress(String),
    /// Input ended before a complete PNG stream or chunk could be read.
    Truncated,
}

impl fmt::Display for PngError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "I/O error: {err}"),
            Self::InvalidSignature => write!(f, "invalid PNG signature"),
            Self::Crc { chunk } => {
                let name = String::from_utf8_lossy(chunk);
                write!(f, "CRC mismatch in chunk '{name}'")
            }
            Self::InvalidChunk(msg) => write!(f, "invalid PNG chunk: {msg}"),
            Self::Unsupported(msg) => write!(f, "unsupported PNG feature: {msg}"),
            Self::Decompress(msg) => write!(f, "zlib decompression failed: {msg}"),
            Self::Truncated => write!(f, "unexpected end of PNG data"),
        }
    }
}

impl std::error::Error for PngError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for PngError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}
