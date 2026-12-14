# pngread

A small, readable, read-only PNG decoder library written in Rust using only `std` plus [`fdeflate`](https://crates.io/crates/fdeflate) for zlib decompression.

## Design Goals

- **Minimal dependency footprint:** Zero C libraries (`libpng`, `zlib`, etc.) and only `fdeflate` (plus its pure-Rust `simd-adler32` dependency) in the dependency tree.
- **Clarity & safety:** Clean, straightforward pure-Rust parsing of PNG chunks, scanline filters, and pixel formats with CRC-32 verification on every chunk, strict chunk-ordering checks, and bounded zlib decompression (`fdeflate::decompress_to_vec_bounded`).
- **Focused scope:** Designed for reading simple, non-interlaced PNG images without the weight of a full image-processing suite.

## Supported Features

| Color Type | Supported Bit Depths | Transparency |
|---|---|---|
| Grayscale (`ColorType::Gray`) | 1, 2, 4, 8, 16-bit | Optional `tRNS` color key |
| RGB (`ColorType::Rgb`) | 8, 16-bit | Optional `tRNS` color key |
| Indexed Palette (`ColorType::Palette`) | 1, 2, 4, 8-bit | `PLTE` + optional `tRNS` alpha table |
| Grayscale + Alpha (`ColorType::GrayAlpha`) | 8, 16-bit | Full alpha channel |
| RGBA (`ColorType::Rgba`) | 8, 16-bit | Full alpha channel |

- **All 5 PNG scanline filters:** `None`, `Sub`, `Up`, `Avg`, and `Paeth`
- **Metadata chunks:** `sRGB` rendering intent (`RenderingIntent`) and `tIME` modification timestamp (`PngTime`)
- **Pixel conversion helpers:** `Image::to_rgba8()` and `Image::to_rgba16()` (preserving full 16-bit precision)
- **Intentionally unsupported:** Adam7 interlacing (`PngError::Unsupported`) and PNG writing; unknown ancillary chunks are safely skipped.

## Installation

```sh
cargo add pngread
```

## Usage

```rust
use pngread::{read_file, PngError};

fn main() -> Result<(), PngError> {
    let image = read_file("pngread-tests/tests/samples/calibration-rgb.png")?;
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
    Ok(())
}
```

You can also inspect headers without decompressing via `read_header(&bytes)`, decode from an in-memory slice with `decode(&bytes)`, or decode from any `std::io::Read` stream with `decode_reader(reader)`.

## Workspace Layout

This repository is organized as a Cargo workspace separating the publishable library crate from its integration tests, sample PNGs, and CLI inspection binary:

- [`pngread/`](pngread/): Pure, read-only PNG decoder library crate ready for publishing to crates.io.
- [`pngread-tests/`](pngread-tests/): Non-publishable crate (`publish = false`) containing integration tests, sample calibration PNG fixtures, and the `info` inspection binary.

### Running Tests and the Inspection Binary

```sh
cargo test --workspace
cargo run --bin info -- pngread-tests/tests/samples/calibration-rgb.png
```

### Packaging and Publishing

```sh
cargo package -p pngread
cargo publish -p pngread
```

## Feedback & Contributions

This is a small, focused library, and **your feedback is genuinely welcome!**

If you try `pngread` in a project or browse the code, please let us know what you think:
- **API ergonomics:** Are the function names, types, or `Image` helpers intuitive for your use case?
- **Edge cases & real-world PNGs:** Did you encounter a valid PNG file that failed to decode or produced unexpected output?
- **Missing features:** Are there specific metadata chunks or conveniences you would find useful?
- **Code review & improvements:** Suggestions for cleaner, faster, or more idiomatic Rust are always appreciated.

Please open an issue or pull request at [github.com/stefc/pngread/issues](https://github.com/stefc/pngread/issues).

## License

Licensed under the [MIT License](pngread/LICENSE).
