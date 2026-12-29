//! Built-in launcher artwork and texture loading.

use super::*;

pub(super) const ICONS: &[(&str, &[u8])] = &[
    ("cardcraft", include_bytes!("../../assets/icons/cardcraft.png")),
    ("photocraft", include_bytes!("../../assets/icons/photocraft.png")),
    ("vectorcraft", include_bytes!("../../assets/icons/vectorcraft.png")),
    ("filmcraft", include_bytes!("../../assets/icons/filmcraft.png")),
    ("lightcraft", include_bytes!("../../assets/icons/lightcraft.png")),
    ("pdfcraft", include_bytes!("../../assets/icons/pdfcraft.png")),
    ("effectcraft", include_bytes!("../../assets/icons/effectcraft.png")),
    ("designcraft", include_bytes!("../../assets/icons/designcraft.png")),
    ("wordcraft", include_bytes!("../../assets/icons/wordcraft.png")),
    ("deckcraft", include_bytes!("../../assets/icons/deckcraft.png")),
    ("gridcraft", include_bytes!("../../assets/icons/gridcraft.png")),
    ("cadcraft", include_bytes!("../../assets/icons/cadcraft.png")),
    ("solidcraft", include_bytes!("../../assets/icons/solidcraft.png")),
    ("soundcraft", include_bytes!("../../assets/icons/soundcraft.png")),
    ("figcraft", include_bytes!("../../assets/icons/figcraft.png")),
    ("hop", include_bytes!("../../assets/icons/hop.png")),
    ("cutcraft", include_bytes!("../../assets/icons/cutcraft.png")),
    ("texturecraft", include_bytes!("../../assets/icons/texturecraft.png")),
    ("materialcraft", include_bytes!("../../assets/icons/materialcraft.png")),
    ("craft-anything", include_bytes!("../../assets/icons/craft-anything.png")),
];

pub(super) fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8], max_w: Option<u32>) -> Option<TextureHandle> {
    let mut img = image::load_from_memory(bytes).ok()?;
    if let Some(mw) = max_w {
        if img.width() > mw {
            let h = (img.height() as f32 * mw as f32 / img.width() as f32).round() as u32;
            img = img.resize_exact(mw, h.max(1), image::imageops::FilterType::Lanczos3);
        }
    }
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(ctx.load_texture(name, color, egui::TextureOptions::LINEAR))
}
