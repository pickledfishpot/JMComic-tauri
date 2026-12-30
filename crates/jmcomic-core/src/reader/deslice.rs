use std::io::Cursor;

use image::{DynamicImage, GenericImage, ImageFormat, ImageReader, Limits, RgbaImage};

use crate::{CoreError, ImagePayload, upstream};

pub(crate) const DEFAULT_SCRAMBLE_ID: u32 = 220980;
const MAX_IMAGE_WIDTH: u32 = 12_000;
const MAX_IMAGE_HEIGHT: u32 = 50_000;
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;

pub(crate) fn deslice_image(
    payload: ImagePayload,
    chapter_id: &str,
    scramble_id: u32,
    picture_name: &str,
) -> Result<ImagePayload, CoreError> {
    if picture_name.is_empty()
        || picture_name.contains('/')
        || picture_name.contains('\\')
        || picture_name == "."
        || picture_name == ".."
    {
        return Err(CoreError::InvalidId("JM 图片文件名不合法".into()));
    }
    let (payload, format) = normalize_image_payload(payload)?;
    if is_animated_image(format, &payload.bytes) {
        return Ok(payload);
    }

    let segments = segmentation_num(chapter_id, scramble_id, picture_name)?;
    if segments <= 1 {
        return Ok(payload);
    }

    let mut reader = ImageReader::new(Cursor::new(&payload.bytes))
        .with_guessed_format()
        .map_err(|_| CoreError::InvalidData("JM 图片格式无法识别".into()))?;
    reader.limits(decoder_limits());
    let image = reader
        .decode()
        .map_err(|_| CoreError::InvalidData("JM 图片解码失败或超出资源限制".into()))?;
    let (width, height) = (image.width(), image.height());
    if height == 0 {
        return Err(CoreError::InvalidData("JM 图片高度不能为零".into()));
    }

    let block_height = height / segments;
    let mut output = RgbaImage::new(width, height);
    let mut target_y = 0;
    for index in (0..segments).rev() {
        let start = index * block_height;
        let end = if index == segments - 1 {
            height
        } else {
            (index + 1) * block_height
        };
        if start == end {
            continue;
        }
        let source = image.crop_imm(0, start, width, end - start);
        output
            .copy_from(&source, 0, target_y)
            .map_err(|_| CoreError::InvalidData("JM 图片反分割边界超出图片尺寸".into()))?;
        target_y += end - start;
    }

    let mut bytes = Vec::new();
    DynamicImage::ImageRgba8(output)
        .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
        .map_err(|_| CoreError::InvalidData("JM 反分割图片编码失败".into()))?;
    Ok(ImagePayload {
        bytes,
        content_type: "image/png".into(),
    })
}

pub(crate) fn segmentation_num(
    chapter_id: &str,
    scramble_id: u32,
    picture_name: &str,
) -> Result<u32, CoreError> {
    let chapter_id = chapter_id
        .parse::<u32>()
        .map_err(|_| CoreError::InvalidId("JM 章节 ID 必须是数字字符串".into()))?;
    if chapter_id < scramble_id {
        return Ok(0);
    }
    if chapter_id < 268_850 {
        return Ok(10);
    }
    let digest = upstream::md5_hex(&format!("{chapter_id}{picture_name}"));
    let last = digest
        .as_bytes()
        .last()
        .copied()
        .ok_or_else(|| CoreError::InvalidData("JM 反分割摘要为空".into()))?;
    if chapter_id > 421_926 {
        Ok((u32::from(last) % 8) * 2 + 2)
    } else {
        Ok((u32::from(last) % 10) * 2 + 2)
    }
}

pub(crate) fn parse_scramble_id(html: &str) -> u32 {
    const PREFIX: &str = "var scramble_id = ";
    html.find(PREFIX)
        .and_then(|index| {
            let value = &html[index + PREFIX.len()..];
            let digits = value
                .as_bytes()
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            value[..digits].parse::<u32>().ok()
        })
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_SCRAMBLE_ID)
}

fn decoder_limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_WIDTH);
    limits.max_image_height = Some(MAX_IMAGE_HEIGHT);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    limits
}

fn detect_format(bytes: &[u8]) -> Result<ImageFormat, CoreError> {
    ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| CoreError::InvalidData("JM 图片格式无法识别".into()))?
        .format()
        .ok_or_else(|| CoreError::InvalidData("JM 图片格式无法识别".into()))
}

fn ensure_content_type(format: ImageFormat, content_type: &str) -> Result<(), CoreError> {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let matches = match format {
        ImageFormat::Jpeg => matches!(mime.as_str(), "image/jpeg" | "image/jpg"),
        ImageFormat::Png => mime == "image/png",
        ImageFormat::WebP => mime == "image/webp",
        ImageFormat::Gif => mime == "image/gif",
        _ => false,
    };
    if matches {
        Ok(())
    } else {
        Err(CoreError::InvalidData(
            "JM 图片 Content-Type 与实际格式不匹配".into(),
        ))
    }
}

pub(crate) fn normalize_image_payload(
    mut payload: ImagePayload,
) -> Result<(ImagePayload, ImageFormat), CoreError> {
    let format = detect_format(&payload.bytes)?;
    ensure_content_type(format, &payload.content_type)?;
    payload.content_type = canonical_content_type(format).into();
    Ok((payload, format))
}

fn canonical_content_type(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Png => "image/png",
        ImageFormat::WebP => "image/webp",
        ImageFormat::Gif => "image/gif",
        _ => "application/octet-stream",
    }
}

fn is_animated_image(format: ImageFormat, bytes: &[u8]) -> bool {
    match format {
        ImageFormat::Gif => true,
        ImageFormat::Png => contains_before(bytes, b"acTL", b"IDAT"),
        ImageFormat::WebP => {
            bytes.len() >= 12
                && &bytes[..4] == b"RIFF"
                && &bytes[8..12] == b"WEBP"
                && (bytes.windows(4).any(|chunk| chunk == b"ANIM")
                    || bytes.windows(4).any(|chunk| chunk == b"ANMF"))
        }
        _ => false,
    }
}

fn contains_before(bytes: &[u8], needle: &[u8], end: &[u8]) -> bool {
    let Some(end_index) = bytes.windows(end.len()).position(|window| window == end) else {
        return false;
    };
    bytes[..end_index]
        .windows(needle.len())
        .any(|window| window == needle)
}

#[cfg(test)]
mod tests {
    use image::{ImageBuffer, Rgb};

    use super::*;

    fn png_from_rows(rows: &[u8], width: u32) -> Vec<u8> {
        let mut image = ImageBuffer::new(width, u32::try_from(rows.len()).unwrap());
        for (y, value) in rows.iter().enumerate() {
            for x in 0..width {
                image.put_pixel(x, y as u32, Rgb([*value, 0, 0]));
            }
        }
        let mut bytes = Vec::new();
        DynamicImage::ImageRgb8(image)
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    fn scrambled_rows(height: u32, segments: u32) -> Vec<u8> {
        let block_height = height / segments;
        let mut rows = Vec::new();
        for index in (0..segments).rev() {
            let start = index * block_height;
            let end = if index == segments - 1 {
                height
            } else {
                (index + 1) * block_height
            };
            rows.extend((start..end).map(|row| u8::try_from(row).unwrap()));
        }
        rows
    }

    #[test]
    fn segmentation_matches_known_boundaries_and_md5_vectors() {
        assert_eq!(segmentation_num("220979", 220980, "00001").unwrap(), 0);
        assert_eq!(segmentation_num("220980", 220980, "00001").unwrap(), 10);
        assert_eq!(segmentation_num("268849", 220980, "00001").unwrap(), 10);
        assert_eq!(segmentation_num("300000", 220980, "00001").unwrap(), 16);
        assert_eq!(segmentation_num("421926", 220980, "00001").unwrap(), 6);
        assert_eq!(segmentation_num("421927", 220980, "00001").unwrap(), 8);
        assert_eq!(segmentation_num("500000", 220980, "00001").unwrap(), 12);
        assert!(segmentation_num("not-a-number", 220980, "00001").is_err());
    }

    #[test]
    fn reverses_horizontal_slices_and_preserves_remainder_rows() {
        let height = 13;
        let source = png_from_rows(
            &(0..height)
                .map(|row| u8::try_from(row).unwrap())
                .collect::<Vec<_>>(),
            2,
        );
        let expected = scrambled_rows(height, 10);
        let result = deslice_image(
            ImagePayload {
                bytes: source,
                content_type: "image/png".into(),
            },
            "220980",
            220980,
            "00001",
        )
        .unwrap();
        assert_eq!(result.content_type, "image/png");

        let decoded = ImageReader::new(Cursor::new(result.bytes))
            .with_guessed_format()
            .unwrap()
            .decode()
            .unwrap();
        let rgb = decoded.to_rgb8();
        for y in 0..height {
            assert_eq!(
                rgb.get_pixel(0, y).0[0],
                expected[usize::try_from(y).unwrap()]
            );
        }
    }

    #[test]
    fn unsegmented_and_animated_images_keep_original_bytes() {
        let original = png_from_rows(&[1, 2, 3], 1);
        let result = deslice_image(
            ImagePayload {
                bytes: original.clone(),
                content_type: "image/png".into(),
            },
            "220979",
            220980,
            "00001",
        )
        .unwrap();
        assert_eq!(result.bytes, original);

        let gif = ImagePayload {
            bytes: b"GIF89a fixture".to_vec(),
            content_type: "image/gif".into(),
        };
        assert_eq!(
            deslice_image(gif.clone(), "220980", 220980, "00001")
                .unwrap()
                .bytes,
            gif.bytes
        );

        let mut apng = b"\x89PNG\r\n\x1a\n".to_vec();
        apng.extend_from_slice(b"....acTL........IDAT");
        let apng = ImagePayload {
            bytes: apng,
            content_type: "image/png".into(),
        };
        assert_eq!(
            deslice_image(apng.clone(), "220980", 220980, "00001")
                .unwrap()
                .bytes,
            apng.bytes
        );

        let webp = ImagePayload {
            bytes: b"RIFF....WEBPANIM".to_vec(),
            content_type: "image/webp".into(),
        };
        assert_eq!(
            deslice_image(webp.clone(), "220980", 220980, "00001")
                .unwrap()
                .bytes,
            webp.bytes
        );
    }

    #[test]
    fn rejects_content_type_mismatch_and_unsafe_picture_names() {
        let result = deslice_image(
            ImagePayload {
                bytes: png_from_rows(&[1], 1),
                content_type: "image/svg+xml".into(),
            },
            "220980",
            220980,
            "00001",
        );
        assert!(matches!(result, Err(CoreError::InvalidData(_))));

        let result = deslice_image(
            ImagePayload {
                bytes: Vec::new(),
                content_type: "image/png".into(),
            },
            "220980",
            220980,
            "../secret",
        );
        assert!(matches!(result, Err(CoreError::InvalidId(_))));
    }

    #[test]
    fn parses_scramble_id_with_documented_fallback() {
        assert_eq!(parse_scramble_id("var scramble_id = 220981;"), 220981);
        assert_eq!(parse_scramble_id("not found"), DEFAULT_SCRAMBLE_ID);
        assert_eq!(
            parse_scramble_id("var scramble_id = ;"),
            DEFAULT_SCRAMBLE_ID
        );
    }
}
