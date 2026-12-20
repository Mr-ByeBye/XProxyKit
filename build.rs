use std::{env, fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=assets");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let year = env!("CARGO_PKG_VERSION_MAJOR");
    let date = env!("CARGO_PKG_VERSION_MINOR").parse::<u16>().unwrap();
    let seq = env!("CARGO_PKG_VERSION_PATCH").parse::<u16>().unwrap();
    let label = format!("v{year}{date:04}{seq:02}");
    println!("cargo:rustc-env=KIT_VERSION={label}");
    let tree = resvg::usvg::Tree::from_data(include_bytes!("assets/kit.svg"), &Default::default())
        .unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut blobs = vec![];
    for s in sizes {
        let mut pix = resvg::tiny_skia::Pixmap::new(s, s).unwrap();
        let scale = s as f32 / tree.size().width();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pix.as_mut(),
        );
        let png = pix.encode_png().unwrap();
        if s == 256 {
            fs::write(out.join("kit.png"), &png).unwrap();
        }
        ico.extend([s as u8, s as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(((6 + sizes.len() * 16 + blobs.len()) as u32).to_le_bytes());
        blobs.extend(png);
    }
    ico.extend(blobs);
    let path = out.join("XProxyKit.ico");
    fs::write(&path, ico).unwrap();
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        let nums = format!("{year},{},{},{seq}", date / 100, date % 100);
        let rc = out.join("kit.rc");
        fs::write(
            &rc,
            format!(
                r#"#pragma code_page(65001)
1 ICON "{}"
1 VERSIONINFO
FILEVERSION {nums}
PRODUCTVERSION {nums}
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "XProxyKit"
   VALUE "ProductName", "XProxyKit"
   VALUE "FileVersion", "{label}"
   VALUE "ProductVersion", "{label}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"#,
                path.display().to_string().replace('\\', "/")
            ),
        )
        .unwrap();
        embed_resource::compile(rc, embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
