//! Gives ComicStudio.exe its icon: three panels on a yellow page. The linker takes the resource file as it is.

use std::{env, fs, path::Path};

/// One resource with a number for its type and its name.
fn resource(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    for n in [0xFFFF, kind, 0xFFFF, name, 0, 0, 0x1010, 1033, 0, 0, 0, 0] {
        out.extend(u16::to_le_bytes(n));
    }
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
    out
}

/// The picture as Windows keeps it in a program: blue, green, red, alpha from the bottom row up, then an empty mask.
fn picture(n: usize) -> Vec<u8> {
    let mut out = vec![];
    for x in [40, n as u32, 2 * n as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(x.to_le_bytes());
    }
    let at = |k: usize| (k * n + 18) / 36;
    for y in (0..n).rev() {
        for x in 0..n {
            let panel = [(4, 4, 14, 32), (17, 4, 32, 19), (17, 22, 32, 32)].iter().any(|b| x >= at(b.0) && y >= at(b.1) && x < at(b.2) && y < at(b.3));
            out.extend(if panel { [0x16, 0x12, 0x11, 0xFF] } else { [0x1F, 0xD2, 0xFF, 0xFF] });
        }
    }
    out.resize(out.len() + n.div_ceil(32) * 4 * n, 0);
    out
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let sizes = [16usize, 24, 32, 48, 256];
    let mut file = resource(0, 0, &[]);
    let mut group: Vec<u8> = [0u16, 1, sizes.len() as u16].iter().flat_map(|n| n.to_le_bytes()).collect();
    for (i, n) in sizes.into_iter().enumerate() {
        let data = picture(n);
        let side = (n % 256) as u8;
        group.extend([side, side, 0, 0, 1, 0, 32, 0]);
        group.extend((data.len() as u32).to_le_bytes());
        group.extend((i as u16 + 1).to_le_bytes());
        file.extend(resource(3, i as u16 + 1, &data));
    }
    file.extend(resource(14, 1, &group));
    let path = Path::new(&env::var("OUT_DIR").expect("cargo sets it")).join("icon.res");
    fs::write(&path, file).expect("the build folder can be written");
    println!("cargo:rustc-link-arg-bin=ComicStudio={}", path.display());
}
