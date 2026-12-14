use pngread::{
    decode, decode_reader, read_file, read_header, ColorType, PngError, PngTime, RenderingIntent,
    Transparency, PNG_SIGNATURE,
};
use std::fs::File;

fn crc32_bytes(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn crc32_u16_be(data: &[u16]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &v in data {
        for b in v.to_be_bytes() {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    0xEDB8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
        }
    }
    !crc
}

fn make_chunk(ty: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in ty.iter().chain(data.iter()) {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                0xEDB8_8320 ^ (crc >> 1)
            } else {
                crc >> 1
            };
        }
    }
    let crc = !crc;

    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(ty);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc.to_be_bytes());
    out
}

fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let len = raw.len() as u16;
    let nlen = !len;
    let mut a = 1u32;
    let mut b = 0u32;
    for &byte in raw {
        a = (a + u32::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    let adler = (b << 16) | a;

    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&len.to_le_bytes());
    z.extend_from_slice(&nlen.to_le_bytes());
    z.extend_from_slice(raw);
    z.extend_from_slice(&adler.to_be_bytes());
    z
}

#[test]
fn test_read_rgb_24bit() {
    let img = read_file("tests/samples/calibration-rgb.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bytes_per_pixel(), 3);
    assert_eq!(img.bit_depth(), 8);
    assert_eq!(img.color_type(), ColorType::Rgb);
    assert_eq!(img.stride(), 160 * 3);
    assert_eq!(img.data.len(), img.stride() * img.height() as usize);
    assert_eq!(img.srgb, Some(RenderingIntent::Perceptual));

    let rgba = img.to_rgba8();
    assert_eq!(rgba.len(), 160 * 90 * 4);
    assert_eq!(&rgba[..4], &[240, 240, 240, 255]);
    assert_eq!(&rgba[rgba.len() - 4..], &[245, 245, 245, 255]);
    assert_eq!(crc32_bytes(&rgba), 0x3191_6231);
}

#[test]
fn test_read_grayscale_8bit() {
    let img = read_file("tests/samples/calibration-gray.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bytes_per_pixel(), 1);
    assert_eq!(img.bit_depth(), 8);
    assert_eq!(img.color_type(), ColorType::Gray);
    assert_eq!(img.stride(), 160);
    assert_eq!(img.data.len(), img.stride() * img.height() as usize);
    assert_eq!(img.srgb, Some(RenderingIntent::Perceptual));

    let rgba = img.to_rgba8();
    assert_eq!(rgba.len(), 160 * 90 * 4);
    assert_eq!(&rgba[..4], &[240, 240, 240, 255]);
    assert_eq!(&rgba[rgba.len() - 4..], &[245, 245, 245, 255]);
    assert_eq!(crc32_bytes(&rgba), 0x4A1E_75DD);
}

#[test]
fn test_read_black_white_1bit() {
    let img = read_file("tests/samples/calibration-bw.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bytes_per_pixel(), 1);
    assert_eq!(img.bit_depth(), 1);
    assert_eq!(img.color_type(), ColorType::Palette);
    assert_eq!(img.stride(), 160 / 8);
    assert_eq!(img.data.len(), img.stride() * img.height() as usize);
    assert_eq!(img.srgb, Some(RenderingIntent::Perceptual));
    assert_eq!(img.palette.as_ref().map(Vec::len), Some(2));

    let rgba = img.to_rgba8();
    assert_eq!(rgba.len(), 160 * 90 * 4);
    assert_eq!(&rgba[..4], &[255, 255, 255, 255]);
    assert_eq!(&rgba[rgba.len() - 4..], &[255, 255, 255, 255]);
    assert_eq!(crc32_bytes(&rgba), 0x13D8_7607);
}

#[test]
fn test_read_header_and_reader_api() {
    let bytes = std::fs::read("tests/samples/calibration-rgb.png").unwrap();
    let header = read_header(&bytes).unwrap();
    assert_eq!(header.width, 160);
    assert_eq!(header.height, 90);
    assert_eq!(header.color_type, ColorType::Rgb);

    let file = File::open("tests/samples/calibration-rgb.png").unwrap();
    let from_reader = decode_reader(file).unwrap();
    assert_eq!(from_reader.header, header);
    assert_eq!(from_reader.to_rgba8(), decode(&bytes).unwrap().to_rgba8());
}

#[test]
fn test_rgba16_fixture() {
    let img = read_file("tests/samples/rgba16.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bit_depth(), 16);
    assert_eq!(img.color_type(), ColorType::Rgba);
    assert_eq!(img.bytes_per_pixel(), 8);
    assert_eq!(img.stride(), 1280);

    let rgba16 = img.to_rgba16();
    assert_eq!(rgba16.len(), 160 * 90 * 4);
    assert_eq!(&rgba16[..4], &[61535, 61508, 61460, 13107]);
    assert_eq!(&rgba16[rgba16.len() - 4..], &[62844, 62880, 62782, 65535]);
    assert_eq!(crc32_u16_be(&rgba16), 0x7A59_5292);

    let rgba8 = img.to_rgba8();
    assert_eq!(&rgba8[..4], &[240, 240, 240, 51]);
    assert_eq!(&rgba8[rgba8.len() - 4..], &[245, 245, 245, 255]);
    assert_eq!(crc32_bytes(&rgba8), 0x1918_0675);
}

#[test]
fn test_gray_alpha8_fixture() {
    let img = read_file("tests/samples/gray-alpha8.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bit_depth(), 8);
    assert_eq!(img.color_type(), ColorType::GrayAlpha);
    assert_eq!(img.stride(), 320);

    let rgba8 = img.to_rgba8();
    assert_eq!(rgba8.len(), 160 * 90 * 4);
    assert_eq!(&rgba8[..4], &[240, 240, 240, 51]);
    assert_eq!(&rgba8[rgba8.len() - 4..], &[245, 245, 245, 255]);
    assert_eq!(crc32_bytes(&rgba8), 0x747A_04E8);
}

#[test]
fn test_palette4_trns_odd_width_fixture() {
    let img = read_file("tests/samples/palette4-trns.png").unwrap();
    assert_eq!(img.width(), 159);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bit_depth(), 4);
    assert_eq!(img.color_type(), ColorType::Palette);
    assert_eq!(img.stride(), 80);
    assert_eq!(img.palette.as_ref().map(Vec::len), Some(16));
    assert_eq!(
        img.transparency,
        Some(Transparency::Palette(vec![0, 128, 255]))
    );

    let rgba8 = img.to_rgba8();
    assert_eq!(rgba8.len(), 159 * 90 * 4);
    assert_eq!(&rgba8[..4], &[237, 235, 232, 255]);
    assert_eq!(&rgba8[rgba8.len() - 4..], &[254, 254, 254, 255]);
    assert_eq!(rgba8[2794 * 4 + 3], 0);
    assert_eq!(rgba8[1513 * 4 + 3], 128);
    assert_eq!(crc32_bytes(&rgba8), 0x47E6_BD6C);
}

#[test]
fn test_gray16_trns_fixture() {
    let img = read_file("tests/samples/gray16-trns.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.bit_depth(), 16);
    assert_eq!(img.color_type(), ColorType::Gray);
    assert_eq!(img.stride(), 320);
    assert_eq!(img.transparency, Some(Transparency::Gray(61511)));

    let rgba16 = img.to_rgba16();
    assert_eq!(rgba16.len(), 160 * 90 * 4);
    assert_eq!(&rgba16[..4], &[61511, 61511, 61511, 0]);
    assert_eq!(rgba16[4 + 3], 0xFFFF);
    assert_eq!(&rgba16[rgba16.len() - 4..], &[62858, 62858, 62858, 65535]);
    assert_eq!(crc32_u16_be(&rgba16), 0xA7C6_4783);
    assert_eq!(crc32_bytes(&img.to_rgba8()), 0x2E25_E38F);
}

#[test]
fn test_rgb8_trns_time_fixture() {
    let img = read_file("tests/samples/rgb8-trns-time.png").unwrap();
    assert_eq!(img.width(), 160);
    assert_eq!(img.height(), 90);
    assert_eq!(img.transparency, Some(Transparency::Rgb(240, 240, 240)));
    assert_eq!(
        img.time,
        Some(PngTime {
            year: 2026,
            month: 12,
            day: 14,
            hour: 6,
            minute: 20,
            second: 0,
        })
    );

    let rgba8 = img.to_rgba8();
    assert_eq!(&rgba8[..4], &[240, 240, 240, 0]);
    assert_eq!(rgba8[4 + 3], 255);
    assert_eq!(&rgba8[rgba8.len() - 4..], &[245, 245, 245, 255]);
    assert_eq!(crc32_bytes(&rgba8), 0xDDA4_ACD1);
}

#[test]
fn test_error_cases() {
    let valid = std::fs::read("tests/samples/calibration-bw.png").unwrap();

    // 1. Invalid signature
    let mut bad_sig = valid.clone();
    bad_sig[0] = 0;
    assert!(matches!(decode(&bad_sig), Err(PngError::InvalidSignature)));

    // 2. Corrupted CRC
    let mut bad_crc = valid.clone();
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0xFF;
    assert!(matches!(decode(&bad_crc), Err(PngError::Crc { .. })));

    // 3. Truncated file
    assert!(matches!(
        decode(&valid[..valid.len() - 5]),
        Err(PngError::Truncated)
    ));

    // 4. Interlaced PNG (Adam7)
    let mut interlaced = PNG_SIGNATURE.to_vec();
    interlaced.extend_from_slice(&make_chunk(
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 1],
    ));
    interlaced.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(&[0, 0])));
    interlaced.extend_from_slice(&make_chunk(b"IEND", &[]));
    assert!(matches!(decode(&interlaced), Err(PngError::Unsupported(_))));

    // 5. Missing PLTE for indexed color
    let mut missing_plte = PNG_SIGNATURE.to_vec();
    missing_plte.extend_from_slice(&make_chunk(
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 3, 0, 0, 0],
    ));
    missing_plte.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(&[0, 0])));
    missing_plte.extend_from_slice(&make_chunk(b"IEND", &[]));
    assert!(matches!(
        decode(&missing_plte),
        Err(PngError::InvalidChunk(_))
    ));

    // 6. Unknown critical chunk -> Unsupported
    let mut unknown_crit = PNG_SIGNATURE.to_vec();
    unknown_crit.extend_from_slice(&make_chunk(
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0],
    ));
    unknown_crit.extend_from_slice(&make_chunk(b"FOOB", b"abc"));
    unknown_crit.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(&[0, 0])));
    unknown_crit.extend_from_slice(&make_chunk(b"IEND", &[]));
    assert!(matches!(
        decode(&unknown_crit),
        Err(PngError::Unsupported(_))
    ));

    // 7. Unknown ancillary chunk -> skipped cleanly
    let mut unknown_anc = PNG_SIGNATURE.to_vec();
    unknown_anc.extend_from_slice(&make_chunk(
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0],
    ));
    unknown_anc.extend_from_slice(&make_chunk(b"tEXt", b"Author\0Stefc"));
    unknown_anc.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(&[0, 42])));
    unknown_anc.extend_from_slice(&make_chunk(b"IEND", &[]));
    let img = decode(&unknown_anc).unwrap();
    assert_eq!(img.to_rgba8(), vec![42, 42, 42, 255]);

    // 8. Non-consecutive IDAT chunks -> InvalidChunk
    let mut non_consec = PNG_SIGNATURE.to_vec();
    non_consec.extend_from_slice(&make_chunk(
        b"IHDR",
        &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0],
    ));
    non_consec.extend_from_slice(&make_chunk(b"IDAT", &zlib_stored(&[0, 42])));
    non_consec.extend_from_slice(&make_chunk(b"tEXt", b"gap"));
    non_consec.extend_from_slice(&make_chunk(b"IDAT", &[]));
    non_consec.extend_from_slice(&make_chunk(b"IEND", &[]));
    assert!(matches!(
        decode(&non_consec),
        Err(PngError::InvalidChunk(_))
    ));
}
