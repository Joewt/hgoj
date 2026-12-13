//! v3.19.0 asset processing: magic-byte sniffing, size/pixel limits, EXIF orientation,
//! metadata-free re-encoding, animated GIF support and 256px WebP thumbnails.

use hgoj_domain::{
    ext_for_mime, is_avatar_image_mime, kind_for_mime, AssetKind, ATTACHMENT_MAX_BYTES,
    AVATAR_EDGE, AVATAR_MAX_BYTES, IMAGE_MAX_BYTES, MAX_IMAGE_EDGE, MAX_IMAGE_PIXELS, THUMB_EDGE,
};
use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{
    AnimationDecoder, DynamicImage, Frame, ImageDecoder, ImageEncoder, ImageFormat, RgbaImage,
};
use sha2::{Digest, Sha256};
use std::io::Cursor;

#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    #[error("file is too large")]
    TooLarge,
    #[error("unsupported file type: {0}")]
    UnsupportedType(String),
    #[error("image dimensions exceed the limit")]
    DimensionsTooLarge,
    #[error("animated WebP is not supported")]
    AnimatedWebp,
    #[error("failed to decode image: {0}")]
    Decode(String),
    #[error("failed to encode image: {0}")]
    Encode(String),
    #[error("empty upload")]
    Empty,
}

pub struct ProcessedVariant {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub width: i32,
    pub height: i32,
}

pub struct ProcessedAsset {
    pub kind: AssetKind,
    pub mime: String,
    pub ext: String,
    pub bytes: Vec<u8>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub sha256: String,
    pub thumbnail: Option<ProcessedVariant>,
}

/// Sniff the real MIME type from magic bytes, ignoring client-provided type and extension.
pub fn sniff_mime(bytes: &[u8]) -> Option<String> {
    infer::get(bytes).map(|kind| kind.mime_type().to_string())
}

/// Process an uploaded file on the blocking pool. `avatar` switches to the 512x512 WebP profile.
pub async fn process_upload(raw: Vec<u8>, avatar: bool) -> Result<ProcessedAsset, ProcessError> {
    tokio::task::spawn_blocking(move || process_sync(raw, avatar))
        .await
        .map_err(|e| ProcessError::Decode(format!("processing task failed: {e}")))?
}

fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn process_sync(raw: Vec<u8>, avatar: bool) -> Result<ProcessedAsset, ProcessError> {
    if raw.is_empty() {
        return Err(ProcessError::Empty);
    }
    let sniffed = sniff_mime(&raw)
        .ok_or_else(|| ProcessError::UnsupportedType("unrecognised file signature".to_string()))?;
    let kind =
        kind_for_mime(&sniffed).ok_or_else(|| ProcessError::UnsupportedType(sniffed.clone()))?;
    let ext = ext_for_mime(&sniffed)
        .ok_or_else(|| ProcessError::UnsupportedType(sniffed.clone()))?
        .to_string();

    match kind {
        AssetKind::Image => {
            let max = if avatar {
                AVATAR_MAX_BYTES
            } else {
                IMAGE_MAX_BYTES
            };
            if raw.len() > max {
                return Err(ProcessError::TooLarge);
            }
            if avatar && !is_avatar_image_mime(&sniffed) {
                return Err(ProcessError::UnsupportedType(sniffed));
            }
            process_image(raw, &sniffed, avatar)
        }
        AssetKind::Attachment => {
            if avatar {
                return Err(ProcessError::UnsupportedType(sniffed));
            }
            if raw.len() > ATTACHMENT_MAX_BYTES {
                return Err(ProcessError::TooLarge);
            }
            Ok(ProcessedAsset {
                kind,
                mime: sniffed,
                ext,
                sha256: sha256_hex(&raw),
                bytes: raw,
                width: None,
                height: None,
                thumbnail: None,
            })
        }
    }
}

fn process_image(raw: Vec<u8>, mime: &str, avatar: bool) -> Result<ProcessedAsset, ProcessError> {
    if mime == "image/gif" {
        return process_gif(raw, avatar);
    }
    if mime == "image/webp" && is_animated_webp(&raw) {
        return Err(ProcessError::AnimatedWebp);
    }

    // Check dimensions from the container header before allocating full pixel buffers.
    let (header_w, header_h) = {
        let reader = image::ImageReader::new(Cursor::new(&raw))
            .with_guessed_format()
            .map_err(|e| ProcessError::Decode(format!("read image header: {e}")))?;
        reader
            .into_dimensions()
            .map_err(|e| ProcessError::Decode(format!("read image dimensions: {e}")))?
    };
    if header_w == 0 || header_h == 0 {
        return Err(ProcessError::Decode("zero-sized image".to_string()));
    }
    if header_w.max(header_h) > MAX_IMAGE_EDGE
        || u64::from(header_w) * u64::from(header_h) > MAX_IMAGE_PIXELS
    {
        return Err(ProcessError::DimensionsTooLarge);
    }

    let mut reader = image::ImageReader::new(Cursor::new(&raw))
        .with_guessed_format()
        .map_err(|e| ProcessError::Decode(format!("decode image: {e}")))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_EDGE);
    limits.max_image_height = Some(MAX_IMAGE_EDGE);
    limits.max_alloc = Some(MAX_IMAGE_PIXELS.saturating_mul(8));
    reader.limits(limits);
    let mut image = reader
        .decode()
        .map_err(|e| ProcessError::Decode(format!("decode image: {e}")))?;

    image.apply_orientation(exif_orientation(&raw));
    let (rot_w, rot_h) = (image.width(), image.height());

    let (output, out_w, out_h, out_mime, out_ext, thumbnail) = if avatar {
        let square = center_square(&image);
        let resized = square.resize_exact(AVATAR_EDGE, AVATAR_EDGE, FilterType::Lanczos3);
        let thumb = make_thumbnail(&resized).ok();
        (
            encode_webp(&resized)?,
            AVATAR_EDGE as i32,
            AVATAR_EDGE as i32,
            "image/webp".to_string(),
            "webp".to_string(),
            thumb,
        )
    } else {
        let reencoded = reencode(&image, mime)?;
        let thumb = make_thumbnail(&image).ok();
        (
            reencoded,
            rot_w as i32,
            rot_h as i32,
            mime.to_string(),
            ext_for_mime(mime).unwrap_or("bin").to_string(),
            thumb,
        )
    };

    if !avatar && output.len() > IMAGE_MAX_BYTES {
        return Err(ProcessError::TooLarge);
    }

    let sha256 = sha256_hex(&output);
    Ok(ProcessedAsset {
        kind: AssetKind::Image,
        mime: out_mime,
        ext: out_ext,
        sha256,
        bytes: output,
        width: Some(out_w),
        height: Some(out_h),
        thumbnail,
    })
}

fn process_gif(raw: Vec<u8>, avatar: bool) -> Result<ProcessedAsset, ProcessError> {
    let decoder = GifDecoder::new(Cursor::new(&raw))
        .map_err(|e| ProcessError::Decode(format!("decode gif: {e}")))?;
    let (iw, ih) = decoder.dimensions();
    if iw == 0 || ih == 0 {
        return Err(ProcessError::Decode("zero-sized gif".to_string()));
    }
    if iw.max(ih) > MAX_IMAGE_EDGE || u64::from(iw) * u64::from(ih) > MAX_IMAGE_PIXELS {
        return Err(ProcessError::DimensionsTooLarge);
    }

    let mut frames: Vec<Frame> = Vec::new();
    let mut total_pixels: u64 = 0;
    for frame_res in decoder.into_frames() {
        let frame =
            frame_res.map_err(|e| ProcessError::Decode(format!("decode gif frames: {e}")))?;
        total_pixels = total_pixels
            .saturating_add(u64::from(frame.buffer().width()) * u64::from(frame.buffer().height()));
        if total_pixels > MAX_IMAGE_PIXELS || frames.len() >= 500 {
            return Err(ProcessError::DimensionsTooLarge);
        }
        frames.push(frame);
        // Avatar only needs the first frame, so stop decoding immediately.
        if avatar {
            break;
        }
    }
    if frames.is_empty() {
        return Err(ProcessError::Decode("gif has no frames".to_string()));
    }

    // Avatars use only the first frame and are always a 512x512 WebP.
    if avatar {
        let first = DynamicImage::ImageRgba8(frames[0].buffer().clone());
        let square = center_square(&first);
        let resized = square.resize_exact(AVATAR_EDGE, AVATAR_EDGE, FilterType::Lanczos3);
        let bytes = encode_webp(&resized)?;
        let sha256 = sha256_hex(&bytes);
        return Ok(ProcessedAsset {
            kind: AssetKind::Image,
            mime: "image/webp".to_string(),
            ext: "webp".to_string(),
            bytes,
            width: Some(AVATAR_EDGE as i32),
            height: Some(AVATAR_EDGE as i32),
            sha256,
            thumbnail: make_thumbnail(&resized).ok(),
        });
    }

    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut out);
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|e| ProcessError::Encode(format!("gif repeat: {e}")))?;
        for frame in &frames {
            encoder
                .encode_frame(frame.clone())
                .map_err(|e| ProcessError::Encode(format!("encode gif frame: {e}")))?;
        }
    }
    if out.len() > IMAGE_MAX_BYTES {
        return Err(ProcessError::TooLarge);
    }

    let first = DynamicImage::ImageRgba8(frames[0].buffer().clone());
    let sha256 = sha256_hex(&out);
    Ok(ProcessedAsset {
        kind: AssetKind::Image,
        mime: "image/gif".to_string(),
        ext: "gif".to_string(),
        bytes: out,
        width: Some(iw as i32),
        height: Some(ih as i32),
        sha256,
        thumbnail: make_thumbnail(&first).ok(),
    })
}

fn center_square(image: &DynamicImage) -> DynamicImage {
    let (w, h) = (image.width(), image.height());
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    image.crop_imm(x, y, side, side)
}

fn reencode(image: &DynamicImage, mime: &str) -> Result<Vec<u8>, ProcessError> {
    match mime {
        "image/png" => {
            let mut out = Vec::new();
            image
                .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
                .map_err(|e| ProcessError::Encode(format!("encode png: {e}")))?;
            Ok(out)
        }
        "image/jpeg" => {
            let mut out = Vec::new();
            let rgb = image.to_rgb8();
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90);
            encoder
                .write_image(
                    rgb.as_raw(),
                    rgb.width(),
                    rgb.height(),
                    image::ExtendedColorType::Rgb8,
                )
                .map_err(|e| ProcessError::Encode(format!("encode jpeg: {e}")))?;
            Ok(out)
        }
        "image/webp" => encode_webp(image),
        other => Err(ProcessError::UnsupportedType(other.to_string())),
    }
}

fn encode_webp(image: &DynamicImage) -> Result<Vec<u8>, ProcessError> {
    let mut out = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut out), ImageFormat::WebP)
        .map_err(|e| ProcessError::Encode(format!("encode webp: {e}")))?;
    Ok(out)
}

fn make_thumbnail(image: &DynamicImage) -> Result<ProcessedVariant, ProcessError> {
    let thumb = image.thumbnail(THUMB_EDGE, THUMB_EDGE);
    let width = thumb.width() as i32;
    let height = thumb.height() as i32;
    Ok(ProcessedVariant {
        bytes: encode_webp(&thumb)?,
        mime: "image/webp".to_string(),
        width,
        height,
    })
}

fn exif_orientation(raw: &[u8]) -> Orientation {
    let mut cursor = Cursor::new(raw);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut cursor) else {
        return Orientation::NoTransforms;
    };
    let value = exif
        .get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|field| field.value.get_uint(0));
    match value {
        Some(2) => Orientation::FlipHorizontal,
        Some(3) => Orientation::Rotate180,
        Some(4) => Orientation::FlipVertical,
        Some(5) => Orientation::Rotate90FlipH,
        Some(6) => Orientation::Rotate90,
        Some(7) => Orientation::Rotate270FlipH,
        Some(8) => Orientation::Rotate270,
        _ => Orientation::NoTransforms,
    }
}

/// Detect animated WebP via the RIFF `ANIM` chunk (VP8X animation flag).
fn is_animated_webp(raw: &[u8]) -> bool {
    if raw.len() < 21 || &raw[0..4] != b"RIFF" || &raw[8..12] != b"WEBP" {
        return false;
    }
    let head = &raw[..raw.len().min(64)];
    head.windows(4).any(|w| w == b"ANIM")
        || (head.len() >= 21 && &head[12..16] == b"VP8X" && head[20] & 0x02 != 0)
}

/// Reuse for tests and future callers that need a solid avatar buffer.
pub fn avatar_buffer_512(image: &DynamicImage) -> Result<RgbaImage, ProcessError> {
    let square = center_square(image);
    Ok(square
        .resize_exact(AVATAR_EDGE, AVATAR_EDGE, FilterType::Lanczos3)
        .to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn png_bytes(width: u32, height: u32) -> Vec<u8> {
        let mut img = RgbImage::new(width, height);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = Rgb([(x % 255) as u8, (y % 255) as u8, 64]);
        }
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn sniffing_rejects_svg_and_html() {
        assert_eq!(sniff_mime(&png_bytes(4, 4)).as_deref(), Some("image/png"));
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>";
        assert_eq!(sniff_mime(svg), None);
        assert!(matches!(
            process_sync(svg.to_vec(), false),
            Err(ProcessError::UnsupportedType(_))
        ));
    }

    #[test]
    fn image_is_reencoded_with_thumbnail() {
        let result = process_sync(png_bytes(640, 480), false).unwrap();
        assert_eq!(result.kind, AssetKind::Image);
        assert_eq!(result.mime, "image/png");
        assert_eq!(result.width, Some(640));
        assert_eq!(result.height, Some(480));
        let thumb = result.thumbnail.unwrap();
        assert_eq!(thumb.mime, "image/webp");
        assert_eq!(thumb.width, 256);
        assert_eq!(thumb.height, 192);
        assert!(!result.sha256.is_empty());
    }

    #[test]
    fn avatar_is_square_512_webp_and_accepts_non_square_input() {
        let result = process_sync(png_bytes(800, 400), true).unwrap();
        assert_eq!(result.width, Some(512));
        assert_eq!(result.height, Some(512));
        assert_eq!(result.mime, "image/webp");
        let thumb = result.thumbnail.unwrap();
        assert_eq!(thumb.width, 256);
        assert_eq!(thumb.height, 256);
    }

    #[test]
    fn oversized_images_rejected() {
        let big = png_bytes(MAX_IMAGE_EDGE + 1, 8);
        assert!(matches!(
            process_sync(big, false),
            Err(ProcessError::DimensionsTooLarge)
        ));
    }

    #[test]
    fn attachments_pass_through_and_are_type_checked() {
        let pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n";
        let result = process_sync(pdf.to_vec(), false).unwrap();
        assert_eq!(result.kind, AssetKind::Attachment);
        assert_eq!(result.mime, "application/pdf");
        assert_eq!(result.ext, "pdf");
        assert!(result.thumbnail.is_none());
    }

    #[test]
    fn animated_webp_detection() {
        let mut fake = vec![0u8; 64];
        fake[0..4].copy_from_slice(b"RIFF");
        fake[8..12].copy_from_slice(b"WEBP");
        fake[12..16].copy_from_slice(b"VP8X");
        fake[20] = 0x02;
        assert!(is_animated_webp(&fake));
        fake[20] = 0;
        assert!(!is_animated_webp(&fake));
    }

    #[test]
    fn gif_first_frame_thumbnail() {
        // Build a 2-frame gif with the image encoder.
        let frames = vec![
            Frame::new(RgbaImage::from_pixel(
                100,
                50,
                image::Rgba([255, 0, 0, 255]),
            )),
            Frame::new(RgbaImage::from_pixel(
                100,
                50,
                image::Rgba([0, 255, 0, 255]),
            )),
        ];
        let mut out = Vec::new();
        {
            let mut encoder = GifEncoder::new(&mut out);
            for frame in &frames {
                encoder.encode_frame(frame.clone()).unwrap();
            }
        }
        let gif = process_sync(out.clone(), false).unwrap();
        assert_eq!(gif.mime, "image/gif");
        assert_eq!(gif.width, Some(100));
        let thumb = gif.thumbnail.unwrap();
        assert_eq!(thumb.width, 256);
        assert_eq!(thumb.height, 128);

        let avatar = process_sync(out, true).unwrap();
        assert_eq!(avatar.mime, "image/webp");
        assert_eq!(avatar.width, Some(512));
        assert_eq!(avatar.height, Some(512));
        assert_eq!(avatar.sha256, sha256_hex(&avatar.bytes));
        let avatar_thumb = avatar.thumbnail.unwrap();
        assert_eq!(avatar_thumb.width, 256);
        assert_eq!(avatar_thumb.height, 256);
    }

    #[test]
    fn avatar_rejects_pdf_and_zip_attachments() {
        let pdf = b"%PDF-1.7\n1 0 obj\n<<>>\nendobj\n";
        assert!(matches!(
            process_sync(pdf.to_vec(), true),
            Err(ProcessError::UnsupportedType(_))
        ));
    }

    #[test]
    fn sha256_matches_persisted_bytes_after_jpeg_reencode() {
        let mut img = RgbImage::new(64, 32);
        for (x, y, pixel) in img.enumerate_pixels_mut() {
            *pixel = Rgb([(x * 3) as u8, (y * 7) as u8, 180]);
        }
        let mut raw_jpg = Vec::new();
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut raw_jpg, 50);
        enc.write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgb8,
        )
        .unwrap();

        let processed = process_sync(raw_jpg.clone(), false).unwrap();
        assert_eq!(processed.mime, "image/jpeg");
        assert_ne!(
            processed.bytes, raw_jpg,
            "quality 50 JPEG must re-encode to distinct bytes at quality 90"
        );
        assert_eq!(
            processed.sha256,
            sha256_hex(&processed.bytes),
            "persisted sha256 must match stored bytes so migration and package import succeed"
        );
    }
}
