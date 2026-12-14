use crate::crc32::crc32;
use crate::error::PngError;

/// A borrowed, CRC-verified PNG chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Chunk<'a> {
    pub ty: [u8; 4],
    pub data: &'a [u8],
}

impl Chunk<'_> {
    /// Returns `true` if the chunk is ancillary (lowercase first byte).
    pub fn is_ancillary(&self) -> bool {
        (self.ty[0] & 0x20) != 0
    }
}

/// Iterates over PNG chunks in a byte slice starting right after the 8-byte signature.
pub(crate) struct ChunkIter<'a> {
    bytes: &'a [u8],
}

impl<'a> ChunkIter<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    fn fail(&mut self, err: PngError) -> Option<Result<Chunk<'a>, PngError>> {
        self.bytes = &[];
        Some(Err(err))
    }
}

impl<'a> Iterator for ChunkIter<'a> {
    type Item = Result<Chunk<'a>, PngError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.bytes.is_empty() {
            return None;
        }
        if self.bytes.len() < 12 {
            return self.fail(PngError::Truncated);
        }

        let len = u32::from_be_bytes([self.bytes[0], self.bytes[1], self.bytes[2], self.bytes[3]]);
        if len > 0x7FFF_FFFF {
            return self.fail(PngError::InvalidChunk("chunk length exceeds 2^31 - 1"));
        }

        let Some(total) = (len as usize).checked_add(12) else {
            return self.fail(PngError::Truncated);
        };
        if total > self.bytes.len() {
            return self.fail(PngError::Truncated);
        }

        let ty = [self.bytes[4], self.bytes[5], self.bytes[6], self.bytes[7]];
        let data = &self.bytes[8..8 + len as usize];
        let crc_start = 8 + len as usize;
        let expected_crc = u32::from_be_bytes([
            self.bytes[crc_start],
            self.bytes[crc_start + 1],
            self.bytes[crc_start + 2],
            self.bytes[crc_start + 3],
        ]);

        if crc32(&ty, data) != expected_crc {
            return self.fail(PngError::Crc { chunk: ty });
        }

        self.bytes = &self.bytes[total..];
        Some(Ok(Chunk { ty, data }))
    }
}
