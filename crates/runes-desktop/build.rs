use std::{env, fs, path::PathBuf};

// One mark for the executable, taskbar and application header.
fn pixel(x: f32, y: f32) -> [u8; 4] {
    let corner = |v: f32| ((v - 32.).abs() - 17.).max(0.);
    if corner(x).hypot(corner(y)) > 15. {
        return [0; 4];
    }
    let line = |a: f32, b: f32, c: f32, d: f32| {
        let (dx, dy) = (c - a, d - b);
        let t = (((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
        (x - a - t * dx).hypot(y - b - t * dy) < 2.45
    };
    if line(21., 49., 21., 14.)
        || line(21., 14., 43., 26.)
        || line(43., 26., 21., 38.)
        || line(32., 32., 45., 48.)
    {
        [255, 255, 255, 255]
    } else if (x - 45.).abs() + (y - 13.).abs() < 5. {
        [175, 242, 188, 255]
    } else {
        [12, 102, 83, 255]
    }
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut pixels = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            pixels.extend(pixel(x as f32 + 0.5, y as f32 + 0.5));
        }
    }
    fs::write(out.join("mark.rgba"), &pixels).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
    for field in [
        40u32 + 64 * 64 * 4 + 512,
        22,
        40,
        64,
        128,
        0x00200001,
        0,
        64 * 64 * 4,
        0,
        0,
        0,
        0,
    ] {
        ico.extend(field.to_le_bytes());
    }
    for row in pixels.chunks_exact(256).rev() {
        for p in row.chunks_exact(4) {
            ico.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    ico.resize(ico.len() + 512, 0);
    let path = out.join("runes.ico");
    fs::write(&path, ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(path.to_str().unwrap())
        .set("FileDescription", "Runes Desktop")
        .set("ProductName", "Runes")
        .compile()
        .unwrap();
}
