use std::fs::File;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=KNIGHT_CLIENT_ASSET_JAR");
    let source = std::env::var_os("KNIGHT_CLIENT_ASSET_JAR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("../KnightOnline_v403.jar"));
    println!("cargo:rerun-if-changed={}", source.display());
    let file = File::open(&source).unwrap_or_else(|err| panic!("Cannot open {}: {err}", source.display()));
    let mut archive = zip::ZipArchive::new(file).expect("read asset JAR");
    let mut icon = Vec::new();
    archive.by_name("icon.png").expect("MIDlet icon").read_to_end(&mut icon).expect("read MIDlet icon");
    embed_windows_icon(&icon);
    let destination = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("assets.zip");
    let mut packed = zip::ZipWriter::new(File::create(destination).expect("create embedded asset archive"));
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).expect("read asset entry");
        if entry.is_file() && !entry.name().ends_with(".class") && !entry.name().starts_with("META-INF/") {
            packed.raw_copy_file(entry).expect("copy asset");
        }
    }
    packed.finish().expect("finalize embedded asset archive");
}

/// A COFF resource object keeps the original MIDlet icon in Explorer without
/// requiring an external resource compiler. Layout: Microsoft PE/COFF .rsrc.
fn embed_windows_icon(png: &[u8]) {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let (machine, relocation): (u16, u16) = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "x86_64" => (0x8664, 3),
        "x86" => (0x14c, 7),
        "aarch64" => (0xaa64, 2),
        arch => panic!("unsupported Windows icon architecture: {arch}"),
    };
    fn u16_at(data: &mut [u8], at: usize, value: u16) { data[at..at + 2].copy_from_slice(&value.to_le_bytes()); }
    fn u32_at(data: &mut [u8], at: usize, value: u32) { data[at..at + 4].copy_from_slice(&value.to_le_bytes()); }
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    // Explorer's small-icon extractor expects a DIB, including an AND mask.
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().expect("decode MIDlet icon");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("MIDlet icon pixels");
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        kind => panic!("unexpected MIDlet icon color type: {kind:?}"),
    };
    let mask_stride = ((width as usize + 31) / 32) * 4;
    let color_size = width as usize * height as usize * 4;
    let mut icon = vec![0; 40 + color_size + mask_stride * height as usize];
    u32_at(&mut icon, 0, 40);
    u32_at(&mut icon, 4, width);
    u32_at(&mut icon, 8, height * 2);
    u16_at(&mut icon, 12, 1);
    u16_at(&mut icon, 14, 32);
    u32_at(&mut icon, 20, color_size as u32);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let source = (y * width as usize + x) * channels;
            let bottom_y = height as usize - 1 - y;
            let target = 40 + (bottom_y * width as usize + x) * 4;
            let alpha = if channels == 4 { pixels[source + 3] } else { 255 };
            icon[target..target + 4].copy_from_slice(&[pixels[source + 2], pixels[source + 1], pixels[source], alpha]);
            if alpha == 0 { icon[40 + color_size + bottom_y * mask_stride + x / 8] |= 0x80 >> (x % 8); }
        }
    }
    let group_at = (160 + icon.len() + 3) & !3;
    let mut resources = vec![0; group_at + 20];
    // Type -> resource ID -> neutral language -> data entry.
    for (at, count) in [(0, 2), (32, 1), (56, 1), (80, 1), (104, 1)] {
        u16_at(&mut resources, at + 14, count);
    }
    for (at, id, next) in [(16, 3, 32), (24, 14, 56), (48, 1, 80), (72, 1, 104)] {
        u32_at(&mut resources, at, id);
        u32_at(&mut resources, at + 4, 0x8000_0000 | next);
    }
    u32_at(&mut resources, 100, 128);
    u32_at(&mut resources, 124, 144);
    u32_at(&mut resources, 128, 160);
    u32_at(&mut resources, 132, icon.len() as u32);
    u32_at(&mut resources, 144, group_at as u32);
    u32_at(&mut resources, 148, 20);
    resources[160..160 + icon.len()].copy_from_slice(&icon);
    u16_at(&mut resources, group_at + 2, 1);
    u16_at(&mut resources, group_at + 4, 1);
    resources[group_at + 6] = if width >= 256 { 0 } else { width as u8 };
    resources[group_at + 7] = if height >= 256 { 0 } else { height as u8 };
    u16_at(&mut resources, group_at + 10, 1);
    u16_at(&mut resources, group_at + 12, 32);
    u32_at(&mut resources, group_at + 14, icon.len() as u32);
    u16_at(&mut resources, group_at + 18, 1);
    let reloc_at = 60 + resources.len();
    let symbol_at = reloc_at + 20;
    let mut object = vec![0; symbol_at + 18 + 4];
    u16_at(&mut object, 0, machine);
    u16_at(&mut object, 2, 1);
    u32_at(&mut object, 8, symbol_at as u32);
    u32_at(&mut object, 12, 1);
    object[20..25].copy_from_slice(b".rsrc");
    u32_at(&mut object, 36, resources.len() as u32);
    u32_at(&mut object, 40, 60);
    u32_at(&mut object, 44, reloc_at as u32);
    u16_at(&mut object, 52, 2);
    u32_at(&mut object, 56, 0x4030_0040);
    object[60..reloc_at].copy_from_slice(&resources);
    for (index, offset) in [128, 144].into_iter().enumerate() {
        u32_at(&mut object, reloc_at + index * 10, offset);
        u16_at(&mut object, reloc_at + index * 10 + 8, relocation);
    }
    object[symbol_at..symbol_at + 8].copy_from_slice(b"rsrcbase");
    u16_at(&mut object, symbol_at + 12, 1);
    object[symbol_at + 16] = 3;
    u32_at(&mut object, symbol_at + 18, 4);
    let path = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("game-icon.o");
    std::fs::write(&path, object).expect("write Windows icon resource");
    println!("cargo:rustc-link-arg-bin=knight_client={}", path.display());
}
