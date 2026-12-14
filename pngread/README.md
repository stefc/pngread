# pngread

A small, readable, read-only PNG decoder library written in Rust using only `std` plus [`fdeflate`](https://crates.io/crates/fdeflate) for zlib decompression.

## Design Goals

- **Minimal dependency footprint:** Zero C libraries (`libpng`, `zlib`, etc.) and only `fdeflate` (plus its pure-Rust `simd-adler32` dependency) in the dependency tree.
- **Clarity & safety:** Clean, straightforward pure-Rust parsing of PNG chunks, scanline filters, and pixel formats with CRC-32 verification on every chunk, strict chunk-ordering checks, and bounded zlib decompression (`fdeflate::decompress_to_vec_bounded`).
- **Focused scope:** Designed for reading simple, non-interlaced PNG images without the weight of a full image-processing suite.

## Supported Features

### Color Types & Bit Depths (Non-Interlaced)

| Color Type | Supported Bit Depths | Transparency |
|---|---|---|
| Grayscale (`ColorType::Gray`) | 1, 2, 4, 8, 16-bit | Optional `tRNS` color key |
| RGB (`ColorType::Rgb`) | 8, 16-bit | Optional `tRNS` color key |
| Indexed Palette (`ColorType::Palette`) | 1, 2, 4, 8-bit | `PLTE` + optional `tRNS` alpha table |
| Grayscale + Alpha (`ColorType::GrayAlpha`) | 8, 16-bit | Full alpha channel |
| RGBA (`ColorType::Rgba`) | 8, 16-bit | Full alpha channel |

### Additional Capabilities

- **All 5 PNG scanline filters:** `None`, `Sub`, `Up`, `Avg`, and `Paeth`
- **Metadata chunks:** `sRGB` rendering intent (`RenderingIntent`) and `tIME` modification timestamp (`PngTime`)
- **Validation:** 8-byte PNG signature check, CRC-32 verification on every chunk, chunk order validation, and checked dimension/buffer bounds
- **Pixel conversion helpers:** `Image::to_rgba8()` and `Image::to_rgba16()` (preserving full 16-bit precision)

### Intentionally Unsupported

- **Adam7 interlaced PNGs:** Returns `Err(PngError::Unsupported(...))`
- **PNG encoding / writing:** This crate is strictly read-only
- **Other ancillary chunks:** Unknown ancillary chunks (e.g., `tEXt`, `gAMA`, `pHYs`) are safely skipped; unknown critical chunks return `PngError::Unsupported`

## Installation

```sh
cargo add pngread
```

Or add to your `Cargo.toml`:

```toml
[dependencies]
pngread = "0.1"
```

## Usage

### Reading a File and Converting to RGBA

```rust
use pngread::{read_file, PngError};

fn main() -> Result<(), PngError> {
    let image = read_file("image.png")?;
    println!(
        "{}x{} ({:?}, {}-bit, stride={} bytes)",
        image.width(),
        image.height(),
        image.color_type(),
        image.bit_depth(),
        image.stride(),
    );

    let rgba8 = image.to_rgba8();
    println!("First pixel (RGBA8): {:?}", &rgba8[..4]);

    if image.bit_depth() == 16 {
        let rgba16 = image.to_rgba16();
        println!("First pixel (RGBA16): {:?}", &rgba16[..4]);
    }
    Ok(())
}
```

### Inspecting the Header or Decoding from a Reader / Slice

```rust
use std::fs::File;
use pngread::{decode, decode_reader, read_header, PngError};

fn inspect(bytes: &[u8]) -> Result<(), PngError> {
    // Parse IHDR without decompressing IDAT chunks
    let header = read_header(bytes)?;
    println!("Header: {}x{}, {:?}", header.width, header.height, header.color_type);

    // Decode from an in-memory slice
    let image = decode(bytes)?;
    println!("Raw unfiltered scanline bytes: {}", image.data.len());
    Ok(())
}

fn from_stream(path: &str) -> Result<(), PngError> {
    let file = File::open(path)?;
    let image = decode_reader(file)?;
    println!("Decoded {}x{}", image.width(), image.height());
    Ok(())
}
```

## API Overview

- **Entry points:** `read_file`, `decode`, `decode_reader`, `read_header`
- **Core structs & enums:** `Image`, `Header`, `ColorType`, `Transparency`, `RenderingIntent`, `PngTime`, `PngError`
- **Image methods:** `width()`, `height()`, `bit_depth()`, `color_type()`, `stride()`, `bytes_per_pixel()`, `to_rgba8()`, `to_rgba16()`

## Feedback & Contributions

This is a small, focused library, and **your feedback is genuinely welcome!**

If you try `pngread` in a project or browse the code, please let us know what you think:
- **API ergonomics:** Are the function names, types, or `Image` helpers intuitive for your use case?
- **Edge cases & real-world PNGs:** Did you encounter a valid PNG file that failed to decode or produced unexpected output?
- **Missing features:** Are there specific metadata chunks or conveniences you would find useful?
- **Code review & improvements:** Suggestions for cleaner, faster, or more idiomatic Rust are always appreciated.

Please open an issue or pull request at [github.com/stefc/pngread/issues](https://github.com/stefc/pngread/issues).

## License

Licensed under the [MIT License](LICENSE).
