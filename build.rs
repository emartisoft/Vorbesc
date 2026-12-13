// Build script: embed the Vorbesc mark into the Windows executable.
//
// The window and taskbar icon is set at runtime by `main.rs`; this script writes
// the same artwork to an `.ico` so Explorer and the Start menu show it too. On
// non-Windows targets nothing is embedded. If the resource compiler is missing,
// the warning is reported but the build continues with the runtime icon only.

include!("src/icon_art.rs");

fn main() {
    println!("cargo:rerun-if-changed=src/icon_art.rs");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    embed_windows_icon();
}

#[cfg(windows)]
fn embed_windows_icon() {
    let out_dir =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo always sets OUT_DIR"));
    let icon_path = out_dir.join("vorbesc.ico");
    std::fs::write(&icon_path, ico_bytes(256)).expect("write the generated icon");

    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon_path.to_str().expect("icon path is valid UTF-8"));
    if let Err(error) = resource.compile() {
        println!(
            "cargo:warning=could not embed the executable icon: {error}; \
             the window icon still uses the generated artwork"
        );
    }
}

/// Encodes the icon as a single-image ICO containing a 32-bit BMP bitmap.
#[cfg(windows)]
fn ico_bytes(size: usize) -> Vec<u8> {
    let pixels = rgba(size);
    let xor_len = size * size * 4;
    let mask_row = size.div_ceil(32) * 4;
    let and_len = mask_row * size;
    let image_len = 40 + xor_len + and_len;

    let mut out = Vec::with_capacity(22 + image_len);

    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());

    // ICONDIRENTRY (0 means 256 pixels)
    let dimension = if size >= 256 { 0 } else { size as u8 };
    out.push(dimension);
    out.push(dimension);
    out.push(0); // palette entries
    out.push(0); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&(image_len as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());

    // BITMAPINFOHEADER; the height covers the XOR bitmap and the AND mask.
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(xor_len as u32).to_le_bytes());
    for _ in 0..4 {
        out.extend_from_slice(&0i32.to_le_bytes()); // ppm and palette fields
    }

    // XOR bitmap: bottom-up BGRA.
    for y in (0..size).rev() {
        for x in 0..size {
            let index = (y * size + x) * 4;
            out.push(pixels[index + 2]);
            out.push(pixels[index + 1]);
            out.push(pixels[index]);
            out.push(pixels[index + 3]);
        }
    }

    // AND mask: zeros; transparency comes from the alpha channel.
    out.resize(out.len() + and_len, 0);
    out
}
