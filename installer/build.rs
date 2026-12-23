use std::env;
use std::fs;
use std::path::PathBuf;

fn parse_version_u64(ver: &str) -> u64 {
    let mut parts = [0u16; 4];
    for (i, part) in ver.split('.').take(4).enumerate() {
        parts[i] = part.parse::<u16>().unwrap_or(0);
    }
    ((parts[0] as u64) << 48)
        | ((parts[1] as u64) << 32)
        | ((parts[2] as u64) << 16)
        | (parts[3] as u64)
}

fn point_in_poly(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi) + 1e-9) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn rounded_rect_sdf(x: f32, y: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let qx = x.abs() - half_w + radius;
    let qy = y.abs() - half_h + radius;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - radius
}

/// Renders a crisp anti-aliased RGBA icon frame (FXLab dark rounded tile + cyan lightning bolt)
fn render_icon_frame(size: u32) -> Vec<u8> {
    let mut dib = Vec::new();
    let w = size as i32;
    let h = (size * 2) as i32; // ICO BITMAPINFOHEADER height is 2x for XOR + AND masks

    // BITMAPINFOHEADER (40 bytes)
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&w.to_le_bytes());
    dib.extend_from_slice(&h.to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes()); // planes
    dib.extend_from_slice(&32u16.to_le_bytes()); // 32bpp BGRA
    dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    dib.extend_from_slice(&(size * size * 4).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());

    // Lightning bolt normalized in [0, 1] x [0, 1]
    let bolt: [(f32, f32); 6] = [
        (0.57, 0.17),
        (0.30, 0.54),
        (0.49, 0.54),
        (0.43, 0.83),
        (0.70, 0.45),
        (0.51, 0.45),
    ];

    let s = size as f32;
    let mut pixels = vec![[0u8; 4]; (size * size) as usize];

    // 4x4 supersampling for razor-sharp edges
    let samples = 4;
    let inv_total = 1.0 / ((samples * samples) as f32);

    for py in 0..size {
        for px in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for sy in 0..samples {
                for sx in 0..samples {
                    let u = (px as f32 + (sx as f32 + 0.5) / samples as f32) / s;
                    let v = (py as f32 + (sy as f32 + 0.5) / samples as f32) / s;

                    let cx = u - 0.5;
                    let cy = v - 0.5;
                    let dist = rounded_rect_sdf(cx, cy, 0.46, 0.46, 0.13);

                    if dist <= 0.0 {
                        // Subtle vertical dark navy gradient background
                        let mut r = 18.0 + v * 12.0;
                        let mut g = 24.0 + v * 14.0;
                        let mut b = 36.0 + v * 18.0;

                        // Soft cyan radial glow in center
                        let radial = ((cx * cx + cy * cy).sqrt() / 0.45).min(1.0);
                        let glow = (1.0 - radial).powi(2) * 0.28;
                        r += glow * 35.0;
                        g += glow * 165.0;
                        b += glow * 235.0;

                        // Crisp inner border
                        if dist > -0.042 {
                            r = 42.0 + (1.0 - v) * 20.0;
                            g = 148.0 + (1.0 - v) * 48.0;
                            b = 212.0 + (1.0 - v) * 38.0;
                        }

                        // Bright cyan-to-white lightning bolt
                        if point_in_poly(u, v, &bolt) {
                            let t = ((v - 0.17) / 0.66).clamp(0.0, 1.0);
                            r = 125.0 * (1.0 - t) + 56.0 * t;
                            g = 232.0 * (1.0 - t) + 189.0 * t;
                            b = 255.0 * (1.0 - t) + 248.0 * t;
                        }

                        acc_r += r;
                        acc_g += g;
                        acc_b += b;
                        acc_a += 255.0;
                    }
                }
            }

            let alpha = (acc_a * inv_total).round().clamp(0.0, 255.0) as u8;
            let (r, g, b) = if acc_a > 0.0 {
                let scale = 255.0 / acc_a;
                (
                    (acc_r * scale).round().clamp(0.0, 255.0) as u8,
                    (acc_g * scale).round().clamp(0.0, 255.0) as u8,
                    (acc_b * scale).round().clamp(0.0, 255.0) as u8,
                )
            } else {
                (0, 0, 0)
            };

            // Bottom-up order for DIB
            let row = (size - 1 - py) as usize;
            pixels[row * size as usize + px as usize] = [b, g, r, alpha];
        }
    }

    for px in &pixels {
        dib.extend_from_slice(px);
    }

    // AND mask (1 bit per pixel, padded to 32-bit rows)
    let mask_row_bytes = (((size + 31) / 32) * 4) as usize;
    let mut mask = vec![0u8; mask_row_bytes * size as usize];
    for py in 0..size {
        let row = (size - 1 - py) as usize;
        for px in 0..size {
            let alpha = pixels[row * size as usize + px as usize][3];
            if alpha < 16 {
                let byte_idx = row * mask_row_bytes + (px / 8) as usize;
                mask[byte_idx] |= 0x80 >> (px % 8);
            }
        }
    }
    dib.extend_from_slice(&mask);
    dib
}

fn generate_ico(out_path: &PathBuf) {
    let sizes: [u32; 4] = [16, 32, 48, 64];
    let frames: Vec<(u32, Vec<u8>)> = sizes.iter().map(|&s| (s, render_icon_frame(s))).collect();

    let mut ico = Vec::new();
    // ICONDIR
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = (6 + 16 * frames.len()) as u32;
    for (s, data) in &frames {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        ico.push(dim); // width
        ico.push(dim); // height
        ico.push(0); // color count
        ico.push(0); // reserved
        ico.extend_from_slice(&1u16.to_le_bytes()); // planes
        ico.extend_from_slice(&32u16.to_le_bytes()); // bit count
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in &frames {
        ico.extend_from_slice(data);
    }

    fs::write(out_path, ico).expect("Failed to write generated fxsearch.ico");
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=../Cargo.toml");
    println!("cargo:rerun-if-changed=../target/release/fx_search.dll");
    println!("cargo:rerun-if-changed=../src/FXSearch.jsx");

    let pkg_ver = env!("CARGO_PKG_VERSION");
    let ver_u64 = parse_version_u64(pkg_ver);
    let ver_quad = format!("{}.0", pkg_ver);
    let orig_filename = format!("FXSearch_Installer_v{}.exe", pkg_ver);

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("fxsearch.ico");
    generate_ico(&ico_path);

    let exec_level = if env::var("PROFILE").as_deref() == Ok("release") {
        "requireAdministrator"
    } else {
        "asInvoker"
    };

    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity
    version="{ver_quad}"
    processorArchitecture="amd64"
    name="FXLab.FXSearch.Installer"
    type="win32"
  />
  <description>FXSearch Installer for Adobe After Effects</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="{exec_level}" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}}" />
      <supportedOS Id="{{1f676c76-80e1-4239-95bb-83d0f6d0da78}}" />
      <supportedOS Id="{{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}}" />
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#,
        ver_quad = ver_quad,
        exec_level = exec_level
    );

    let mut res = winres::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("Valid icon path"));
    res.set_manifest(&manifest);
    res.set_version_info(winres::VersionInfo::FILEVERSION, ver_u64);
    res.set_version_info(winres::VersionInfo::PRODUCTVERSION, ver_u64);
    res.set("FileDescription", "FXSearch Installer for Adobe After Effects");
    res.set("ProductName", "FXSearch Installer");
    res.set("CompanyName", "FXLab");
    res.set("LegalCopyright", "Copyright (c) 2026 FXLab. All rights reserved.");
    res.set("OriginalFilename", &orig_filename);
    res.set("InternalName", "FXSearch_Installer");
    res.set("FileVersion", &ver_quad);
    res.set("ProductVersion", pkg_ver);
    res.compile()
        .expect("Failed to compile FXSearch Installer Windows resources");
}
