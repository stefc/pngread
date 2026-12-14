use crate::chunk::ChunkIter;
use crate::error::PngError;
use crate::filter;
use crate::header::Header;
use crate::image::Image;
use crate::types::{
    ColorType, PngTime, RenderingIntent, Transparency, IDAT, IEND, IHDR, PLTE, PNG_SIGNATURE,
    SRGB, TIME, TRNS,
};

/// Parses only the `IHDR` header from PNG bytes without decompressing image data.
pub fn read_header(bytes: &[u8]) -> Result<Header, PngError> {
    if bytes.len() < PNG_SIGNATURE.len() || bytes[..8] != PNG_SIGNATURE {
        return Err(PngError::InvalidSignature);
    }
    let mut chunks = ChunkIter::new(&bytes[8..]);
    let first = chunks.next().ok_or(PngError::Truncated)??;
    if first.ty != IHDR {
        return Err(PngError::InvalidChunk("first chunk must be IHDR"));
    }
    Header::parse_ihdr(first.data)
}

/// Decodes a complete PNG byte slice into an [`Image`].
pub fn decode(bytes: &[u8]) -> Result<Image, PngError> {
    if bytes.len() < PNG_SIGNATURE.len() || bytes[..8] != PNG_SIGNATURE {
        return Err(PngError::InvalidSignature);
    }

    let mut chunks = ChunkIter::new(&bytes[8..]);
    let first = chunks.next().ok_or(PngError::Truncated)??;
    if first.ty != IHDR {
        return Err(PngError::InvalidChunk("first chunk must be IHDR"));
    }
    let header = Header::parse_ihdr(first.data)?;

    let mut palette: Option<Vec<[u8; 3]>> = None;
    let mut transparency: Option<Transparency> = None;
    let mut srgb: Option<RenderingIntent> = None;
    let mut time: Option<PngTime> = None;
    let mut idat = Vec::new();
    let mut seen_idat = false;
    let mut idat_finished = false;
    let mut seen_iend = false;

    for chunk_res in chunks {
        let chunk = chunk_res?;
        match chunk.ty {
            IHDR => return Err(PngError::InvalidChunk("duplicate IHDR chunk")),
            PLTE => {
                if seen_idat {
                    return Err(PngError::InvalidChunk("PLTE must appear before IDAT"));
                }
                if palette.is_some() {
                    return Err(PngError::InvalidChunk("duplicate PLTE chunk"));
                }
                if matches!(header.color_type, ColorType::Gray | ColorType::GrayAlpha) {
                    return Err(PngError::InvalidChunk("PLTE not allowed for grayscale"));
                }
                if chunk.data.is_empty()
                    || chunk.data.len() > 768
                    || !chunk.data.len().is_multiple_of(3)
                {
                    return Err(PngError::InvalidChunk("invalid PLTE length"));
                }
                let entries = chunk.data.len() / 3;
                if header.color_type == ColorType::Palette
                    && entries > (1usize << header.bit_depth)
                {
                    return Err(PngError::InvalidChunk(
                        "PLTE contains more entries than allowed by bit depth",
                    ));
                }
                let colors = chunk.data.as_chunks::<3>().0.to_vec();
                palette = Some(colors);
            }
            TRNS => {
                if seen_idat {
                    return Err(PngError::InvalidChunk("tRNS must appear before IDAT"));
                }
                if transparency.is_some() {
                    return Err(PngError::InvalidChunk("duplicate tRNS chunk"));
                }
                transparency = Some(parse_trns(chunk.data, &header, palette.as_deref())?);
            }
            SRGB => {
                if chunk.data.len() != 1 {
                    return Err(PngError::InvalidChunk("sRGB chunk must be 1 byte"));
                }
                let intent = RenderingIntent::from_byte(chunk.data[0])
                    .ok_or(PngError::InvalidChunk("invalid sRGB rendering intent"))?;
                srgb = Some(intent);
            }
            TIME => {
                time = Some(parse_time(chunk.data)?);
            }
            IDAT => {
                if idat_finished {
                    return Err(PngError::InvalidChunk("IDAT chunks must be consecutive"));
                }
                seen_idat = true;
                idat.extend_from_slice(chunk.data);
            }
            IEND => {
                if !chunk.data.is_empty() {
                    return Err(PngError::InvalidChunk("IEND chunk must be empty"));
                }
                seen_iend = true;
                break;
            }
            _ => {
                if seen_idat {
                    idat_finished = true;
                }
                if !chunk.is_ancillary() {
                    return Err(PngError::Unsupported("unknown critical chunk"));
                }
            }
        }
    }

    if !seen_iend {
        return Err(PngError::Truncated);
    }
    if !seen_idat {
        return Err(PngError::InvalidChunk("missing IDAT chunk"));
    }
    if header.color_type == ColorType::Palette && palette.is_none() {
        return Err(PngError::InvalidChunk(
            "missing PLTE chunk for indexed color",
        ));
    }

    let expected_raw = header
        .checked_raw_len()
        .ok_or(PngError::InvalidChunk("image dimensions overflow"))?;
    let raw = fdeflate::decompress_to_vec_bounded(&idat, expected_raw).map_err(|err| match err {
        fdeflate::BoundedDecompressionError::DecompressionError { inner } => {
            PngError::Decompress(format!("{inner:?}"))
        }
        fdeflate::BoundedDecompressionError::OutputTooLarge { .. } => {
            PngError::Decompress("decompressed data exceeds expected IHDR size".to_string())
        }
    })?;
    let data = filter::unfilter(&raw, &header)?;

    Ok(Image {
        header,
        palette,
        transparency,
        srgb,
        time,
        data,
    })
}

fn parse_trns(
    data: &[u8],
    header: &Header,
    palette: Option<&[[u8; 3]]>,
) -> Result<Transparency, PngError> {
    match header.color_type {
        ColorType::Gray => {
            if data.len() != 2 {
                return Err(PngError::InvalidChunk(
                    "grayscale tRNS chunk must be 2 bytes",
                ));
            }
            Ok(Transparency::Gray(u16::from_be_bytes([data[0], data[1]])))
        }
        ColorType::Rgb => {
            if data.len() != 6 {
                return Err(PngError::InvalidChunk("RGB tRNS chunk must be 6 bytes"));
            }
            Ok(Transparency::Rgb(
                u16::from_be_bytes([data[0], data[1]]),
                u16::from_be_bytes([data[2], data[3]]),
                u16::from_be_bytes([data[4], data[5]]),
            ))
        }
        ColorType::Palette => {
            let pal = palette.ok_or(PngError::InvalidChunk("tRNS must appear after PLTE"))?;
            if data.is_empty() || data.len() > pal.len() {
                return Err(PngError::InvalidChunk("invalid palette tRNS length"));
            }
            Ok(Transparency::Palette(data.to_vec()))
        }
        ColorType::GrayAlpha | ColorType::Rgba => Err(PngError::InvalidChunk(
            "tRNS not allowed for color types with alpha channel",
        )),
    }
}

fn parse_time(data: &[u8]) -> Result<PngTime, PngError> {
    if data.len() != 7 {
        return Err(PngError::InvalidChunk("tIME chunk must be 7 bytes"));
    }
    let year = u16::from_be_bytes([data[0], data[1]]);
    let month = data[2];
    let day = data[3];
    let hour = data[4];
    let minute = data[5];
    let second = data[6];
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return Err(PngError::InvalidChunk("invalid tIME timestamp values"));
    }
    Ok(PngTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}
