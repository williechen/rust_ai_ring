use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};

pub const INPUT_MAX: usize = 10 * 1024 * 1024;
pub const PNG_MAX: usize = 2 * 1024 * 1024;
pub struct CanonicalPng {
    pub bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
}
pub fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn validated_png(candidate: &str) -> Result<CanonicalPng, String> {
    let bad = "圖片無效，請選 10 MiB 以下的靜態 PNG、JPEG 或 WebP";
    if candidate.len() > INPUT_MAX.div_ceil(3) * 4 {
        return Err(bad.into());
    }
    let bytes = STANDARD.decode(candidate).map_err(|_| bad)?;
    if bytes.len() > INPUT_MAX {
        return Err(bad.into());
    }
    let format = image::guess_format(&bytes).map_err(|_| bad)?;
    match format {
        ImageFormat::Png => {
            // 檢查逐 chunk 的結構，不能只判斷副檔名或搜尋任意字串。
            let mut cursor: &[u8] = &bytes[8..];
            loop {
                let header = cursor.get(..8).ok_or(bad)?;
                let count = u32::from_be_bytes(header[..4].try_into().map_err(|_| bad)?) as usize;
                let chunk = &header[4..8];
                let size = count.checked_add(12).ok_or(bad)?;
                cursor = cursor.get(size..).ok_or(bad)?;
                if matches!(chunk, b"acTL" | b"fcTL" | b"fdAT") {
                    return Err(bad.into());
                }
                if chunk == b"IEND" {
                    if count != 0 || !cursor.is_empty() {
                        return Err(bad.into());
                    }
                    break;
                }
            }
        }
        ImageFormat::WebP => {
            let stream =
                image::codecs::webp::WebPDecoder::new(Cursor::new(&bytes)).map_err(|_| bad)?;
            if stream.has_animation() {
                return Err(bad.into());
            }
        }
        ImageFormat::Jpeg => {}
        _ => return Err(bad.into()),
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(144 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| bad)?;
    let (width, height) = decoder.dimensions();
    if !(64..=4096).contains(&width)
        || !(64..=4096).contains(&height)
        || u64::from(width) * u64::from(height) > 16_777_216
    {
        return Err("圖片寬高須為 64 到 4096 像素".into());
    }
    let orientation = decoder.orientation().map_err(|_| bad)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(|_| bad)?;
    img.apply_orientation(orientation);
    if img.width().max(img.height()) > 512 {
        img = img.resize(512, 512, image::imageops::FilterType::Lanczos3);
    }
    let img = DynamicImage::ImageRgba8(img.to_rgba8());
    let mut png = Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png).map_err(|_| bad)?;
    let bytes = png.into_inner();
    if bytes.len() > PNG_MAX {
        return Err("正規化 PNG 超過 2 MiB".into());
    }
    Ok(CanonicalPng {
        bytes,
        width: img.width(),
        height: img.height(),
    })
}
pub fn png_uri(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

pub fn read_png(file: impl Read, sha: &str, size: i64) -> Result<String, String> {
    let error = "待機外觀檔案遺失或損毀";
    let mut bytes = Vec::new();
    file.take((PNG_MAX + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| error)?;
    if bytes.len() > PNG_MAX || bytes.len() as i64 != size || hash(&bytes) != sha {
        return Err(error.into());
    }
    Ok(png_uri(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pcm2002_unit_001_only_static_bounded_images() {
        let bytes = image::RgbaImage::from_pixel(80, 96, image::Rgba([21, 57, 203, 77]));
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(bytes)
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let img = validated_png(&STANDARD.encode(png.get_ref())).unwrap();
        assert_eq!((img.width, img.height), (80, 96));
        assert!(read_png(Cursor::new(&img.bytes), "invalid", img.bytes.len() as i64).is_err());
        assert!(validated_png(&STANDARD.encode(b"<svg/>")).is_err());
        let mut animated = png.into_inner();
        animated.splice(8..8, [0, 0, 0, 0, b'a', b'c', b'T', b'L', 0, 0, 0, 0]);
        assert!(validated_png(&STANDARD.encode(animated)).is_err());
    }
}
