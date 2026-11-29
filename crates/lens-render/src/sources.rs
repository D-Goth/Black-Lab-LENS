use std::path::Path;

use crate::RenderError;

const MAX_SIDE: u32 = 8192;

// [RND-11]
pub fn parse_hex_color(hex: &str) -> Option<[u8; 3]> {
    if hex.len() != 7 || !hex.starts_with('#') {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(1)?, byte(3)?, byte(5)?])
}

// [RND-12]
pub fn color_image(hex: &str) -> Option<(u32, u32, Vec<u8>)> {
    let [r, g, b] = parse_hex_color(hex)?;
    Some((4, 4, [r, g, b, 255].repeat(16)))
}

// [RND-13]
pub fn decode_image(path: &Path) -> Result<(u32, u32, Vec<u8>), RenderError> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| RenderError::Image(e.to_string()))?
        .with_guessed_format()
        .map_err(|e| RenderError::Image(e.to_string()))?;
    let (w, h) = reader
        .into_dimensions()
        .map_err(|e| RenderError::Image(e.to_string()))?;
    if w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return Err(RenderError::Size);
    }
    let img = image::ImageReader::open(path)
        .map_err(|e| RenderError::Image(e.to_string()))?
        .with_guessed_format()
        .map_err(|e| RenderError::Image(e.to_string()))?
        .decode()
        .map_err(|e| RenderError::Image(e.to_string()))?
        .into_rgba8();
    Ok((img.width(), img.height(), img.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn couleurs_hexadecimales() {
        assert_eq!(parse_hex_color("#ff8000"), Some([255, 128, 0]));
        assert_eq!(parse_hex_color("#ff80"), None);
        assert_eq!(parse_hex_color("ff8000a"), None);
        assert_eq!(parse_hex_color("#gg0000"), None);
        let (w, h, px) = color_image("#102030").unwrap();
        assert_eq!((w, h, px.len()), (4, 4, 64));
        assert_eq!(&px[..4], &[16, 32, 48, 255]);
    }
}
