use std::env;
use std::process;

fn main() {
    let Some(path) = env::args().nth(1) else {
        eprintln!("Usage: cargo run --bin info -- <path.png>");
        process::exit(2);
    };

    match pngread::read_file(&path) {
        Ok(img) => {
            println!("File: {path}");
            println!(
                "Dimensions: {}x{}, {}-bit {:?} (stride={}, bpp={})",
                img.width(),
                img.height(),
                img.bit_depth(),
                img.color_type(),
                img.stride(),
                img.bytes_per_pixel()
            );
            if let Some(srgb) = img.srgb {
                println!("sRGB intent: {srgb:?}");
            }
            if let Some(t) = img.time {
                println!(
                    "tIME: {:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                    t.year, t.month, t.day, t.hour, t.minute, t.second
                );
            }
            if let Some(pal) = &img.palette {
                println!("Palette entries: {}", pal.len());
            }
            if let Some(trns) = &img.transparency {
                println!("Transparency: {trns:?}");
            }
            let rgba8 = img.to_rgba8();
            if rgba8.len() >= 4 {
                println!("First pixel (RGBA8): {:?}", &rgba8[..4]);
            }
            if img.bit_depth() == 16 {
                let rgba16 = img.to_rgba16();
                if rgba16.len() >= 4 {
                    println!("First pixel (RGBA16): {:?}", &rgba16[..4]);
                }
            }
        }
        Err(err) => {
            eprintln!("Error reading {path}: {err}");
            process::exit(1);
        }
    }
}
