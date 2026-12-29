use flate2::{write::ZlibEncoder, Compression};
use std::env;
use std::f32::consts::PI;
use std::fs;
use std::io::Write;
use std::path::PathBuf;

/// Renders a crisp supersampled Yuyuko sakura + light-blue/pink rounded badge icon (RGBA).
fn render_icon_rgba(size: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    let samples = if size <= 64 { 4usize } else { 2usize };
    let inv_s = 1.0 / (samples as f32);
    let inv_n = 1.0 / ((samples * samples) as f32);

    for y in 0..size {
        for x in 0..size {
            let mut acc_r = 0.0_f32;
            let mut acc_g = 0.0_f32;
            let mut acc_b = 0.0_f32;
            let mut acc_a = 0.0_f32;

            for sy in 0..samples {
                for sx in 0..samples {
                    // Normalized coordinates in [-1, 1]
                    let u = ((x as f32 + (sx as f32 + 0.5) * inv_s) / size as f32) * 2.0 - 1.0;
                    let v = ((y as f32 + (sy as f32 + 0.5) * inv_s) / size as f32) * 2.0 - 1.0;

                    // Soft circular/squircle badge SDF
                    let ax = u.abs();
                    let ay = v.abs();
                    let rr = (ax.powf(2.6) + ay.powf(2.6)).powf(1.0 / 2.6);
                    if rr > 0.94 {
                        continue;
                    }
                    let badge_a = ((0.94 - rr) / 0.045).clamp(0.0, 1.0);

                    // Diagonal sky-blue -> sakura-pink gradient
                    let gt = ((u * 0.32 + v * 0.68) * 0.5 + 0.5).clamp(0.0, 1.0);
                    let mut r = 114.0 + (250.0 - 114.0) * gt;
                    let mut g = 204.0 + (150.0 - 204.0) * gt;
                    let mut b = 252.0 + (202.0 - 252.0) * gt;

                    // Subtle inner luminous top highlight
                    let dist = (u * u + v * v).sqrt();
                    let top_glow = ((-v - 0.15) * 1.1).clamp(0.0, 1.0) * (1.0 - dist).clamp(0.0, 1.0);
                    r += top_glow * 38.0;
                    g += top_glow * 32.0;
                    b += top_glow * 24.0;

                    // Crisp white outer rim so it pops on dark & light Windows taskbars
                    if rr > 0.80 && rr < 0.885 {
                        r = 255.0;
                        g = 248.0;
                        b = 253.0;
                    } else if rr >= 0.885 {
                        // Subtle deep rose-blue edge outline for contrast on white taskbars
                        r = 104.0 + (214.0 - 104.0) * gt;
                        g = 152.0 + (98.0 - 152.0) * gt;
                        b = 216.0 + (152.0 - 216.0) * gt;
                    }

                    // Stylized 5-petal sakura blossom with authentic notched tips
                    let theta = v.atan2(u) + PI * 0.5;
                    let petal_wave = (5.0 * theta).cos(); // +1 at petal center, -1 between petals
                    // Create rounded petal lobes with a tiny notch at each tip
                    let lobe = ((petal_wave + 1.0) * 0.5).clamp(0.0, 1.0).powf(0.52);
                    let tip_notch = (1.0 - ((5.0 * theta).sin().abs() * 3.8).clamp(0.0, 1.0)) * 0.085;
                    let petal_r = 0.24 + 0.44 * lobe - tip_notch * lobe.powf(2.0);

                    if dist < petal_r && dist > 0.145 {
                        let t_rad = ((dist - 0.145) / (petal_r - 0.145).max(0.01)).clamp(0.0, 1.0);
                        // Soft blush center fading to pure sakura white at tips
                        r = 255.0;
                        g = 216.0 + 34.0 * t_rad;
                        b = 236.0 + 16.0 * t_rad;
                    } else if dist <= 0.145 {
                        // Vibrant Yuyuko sakura-rose center core
                        let inner_glow = (1.0 - dist / 0.145).clamp(0.0, 1.0);
                        r = 236.0 + 19.0 * inner_glow;
                        g = 86.0 + 68.0 * inner_glow;
                        b = 154.0 + 44.0 * inner_glow;
                    }

                    // Tiny golden-white stamen sparkle dots around core
                    if dist > 0.16 && dist < 0.27 {
                        let s_wave = (5.0 * (theta + PI / 5.0)).cos();
                        if s_wave > 0.94 && (dist - 0.215).abs() < 0.032 {
                            r = 248.0;
                            g = 128.0;
                            b = 178.0;
                        }
                    }

                    acc_r += r.clamp(0.0, 255.0) * badge_a;
                    acc_g += g.clamp(0.0, 255.0) * badge_a;
                    acc_b += b.clamp(0.0, 255.0) * badge_a;
                    acc_a += badge_a;
                }
            }

            let idx = (y * size + x) * 4;
            if acc_a > 0.0 {
                out[idx] = (acc_r / acc_a).round().clamp(0.0, 255.0) as u8;
                out[idx + 1] = (acc_g / acc_a).round().clamp(0.0, 255.0) as u8;
                out[idx + 2] = (acc_b / acc_a).round().clamp(0.0, 255.0) as u8;
                out[idx + 3] = (acc_a * inv_n * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    out
}

/// Builds a 32-bit BGRA DIB icon image payload (BITMAPINFOHEADER + bottom-up BGRA + AND mask).
fn encode_icon_dib(rgba: &[u8], size: usize) -> Vec<u8> {
    let w = size as u32;
    let h = size as u32;
    let and_row_bytes = (w.div_ceil(32) * 4) as usize;
    let xor_bytes = size * size * 4;
    let and_bytes = and_row_bytes * size;
    let mut buf = Vec::with_capacity(40 + xor_bytes + and_bytes);

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    buf.extend_from_slice(&((h * 2) as i32).to_le_bytes()); // biHeight (doubled for XOR + AND)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // biCompression = BI_RGB
    buf.extend_from_slice(&((xor_bytes + and_bytes) as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    buf.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // Bottom-up BGRA pixels
    for y in (0..size).rev() {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            buf.push(rgba[idx + 2]); // B
            buf.push(rgba[idx + 1]); // G
            buf.push(rgba[idx]);     // R
            buf.push(rgba[idx + 3]); // A
        }
    }

    // Bottom-up 1-bit AND mask (1 = transparent, 0 = opaque)
    for y in (0..size).rev() {
        let mut row = vec![0u8; and_row_bytes];
        for x in 0..size {
            let alpha = rgba[(y * size + x) * 4 + 3];
            if alpha < 16 {
                row[x / 8] |= 0x80 >> (x % 8);
            }
        }
        buf.extend_from_slice(&row);
    }

    buf
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let crc_start = out.len();
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let checksum = crc32(&out[crc_start..]);
    out.extend_from_slice(&checksum.to_be_bytes());
}

#[inline]
fn paeth_predictor(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

/// Encodes an RGBA image as a compact PNG (Paeth-filtered + max zlib compression) for modern Windows icons.
fn encode_icon_png(rgba: &[u8], size: usize) -> Vec<u8> {
    let row_bytes = size * 4;
    let mut filtered = Vec::with_capacity((row_bytes + 1) * size);
    for y in 0..size {
        let row = &rgba[y * row_bytes..(y + 1) * row_bytes];
        let prev = if y > 0 {
            Some(&rgba[(y - 1) * row_bytes..y * row_bytes])
        } else {
            None
        };
        filtered.push(4); // PNG Filter Type 4: Paeth (best compression for smooth 2D gradients)
        for x in 0..row_bytes {
            let left = if x >= 4 { row[x - 4] } else { 0 };
            let up = prev.map_or(0, |p| p[x]);
            let up_left = if x >= 4 {
                prev.map_or(0, |p| p[x - 4])
            } else {
                0
            };
            filtered.push(row[x].wrapping_sub(paeth_predictor(left, up, up_left)));
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder
        .write_all(&filtered)
        .expect("zlib compression failed");
    let compressed = encoder.finish().expect("zlib finish failed");

    let mut png = Vec::with_capacity(64 + compressed.len());
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]); // PNG signature

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(size as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(size as u32).to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 6; // color type: RGBA
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &compressed);
    push_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_ico(path: &PathBuf, images: &[(usize, Vec<u8>)]) {
    let mut ico = Vec::new();
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes()); // 1 = ICO
    ico.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset = (6 + images.len() * 16) as u32;
    for (size, data) in images {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        ico.push(dim);
        ico.push(dim);
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in images {
        ico.extend_from_slice(data);
    }

    let _ = fs::write(path, ico);
}

fn push_res_entry(out: &mut Vec<u8>, res_type: u16, res_name: u16, data: &[u8]) {
    let data_size = data.len() as u32;
    let header_size = 32u32;
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(&header_size.to_le_bytes());
    // Numeric TYPE & NAME ordinals
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_type.to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&res_name.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&0x0030u16.to_le_bytes()); // MemoryFlags (MOVEABLE | PURE)
    out.extend_from_slice(&0x0409u16.to_le_bytes()); // LanguageId (en-US)
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    // Align to 4-byte boundary
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn build_res(images: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut res = Vec::new();
    // Mandatory empty 32-byte null resource header at start of .res file
    push_res_entry(&mut res, 0, 0, &[]);

    // RT_ICON = 3 (IDs 1..=N)
    for (idx, (_, data)) in images.iter().enumerate() {
        push_res_entry(&mut res, 3, (idx + 1) as u16, data);
    }

    // RT_GROUP_ICON = 14 (ID 1 = default app icon read by Explorer & Taskbar)
    let mut group = Vec::with_capacity(6 + images.len() * 14);
    group.extend_from_slice(&0u16.to_le_bytes()); // idReserved
    group.extend_from_slice(&1u16.to_le_bytes()); // idType (1 = icon)
    group.extend_from_slice(&(images.len() as u16).to_le_bytes());
    for (idx, (size, data)) in images.iter().enumerate() {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        group.push(dim); // bWidth
        group.push(dim); // bHeight
        group.push(0);   // bColorCount
        group.push(0);   // bReserved
        group.extend_from_slice(&1u16.to_le_bytes()); // wPlanes
        group.extend_from_slice(&32u16.to_le_bytes()); // wBitCount
        group.extend_from_slice(&(data.len() as u32).to_le_bytes()); // dwBytesInRes
        group.extend_from_slice(&((idx + 1) as u16).to_le_bytes()); // nID
    }
    push_res_entry(&mut res, 14, 1, &group);

    res
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    let images: Vec<(usize, Vec<u8>)> = sizes
        .iter()
        .map(|&s| {
            let rgba = render_icon_rgba(s);
            let encoded = if s >= 64 {
                encode_icon_png(&rgba, s)
            } else {
                encode_icon_dib(&rgba, s)
            };
            (s, encoded)
        })
        .collect();

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let res_path = out_dir.join("yuyuko.res");
    let res_bytes = build_res(&images);
    fs::write(&res_path, res_bytes).expect("Failed to write yuyuko.res");

    // Also save standalone assets/yuyuko.ico
    if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        let assets_dir = PathBuf::from(manifest_dir).join("assets");
        let _ = fs::create_dir_all(&assets_dir);
        write_ico(&assets_dir.join("yuyuko.ico"), &images);
    }

    println!("cargo:rustc-link-arg-bins={}", res_path.display());

    // Enable dead-code & identical-COMDAT folding in release builds on MSVC/lld-link
    if env::var("PROFILE").as_deref() == Ok("release") {
        println!("cargo:rustc-link-arg-bins=/OPT:REF");
        println!("cargo:rustc-link-arg-bins=/OPT:ICF");
    }
}
