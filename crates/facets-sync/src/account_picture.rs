use image::{
    codecs::jpeg::{JpegDecoder, JpegEncoder},
    DynamicImage, ImageDecoder, ImageEncoder,
};
use std::io::Cursor;

pub const MAX_ACCOUNT_PICTURE_BYTES: usize = 256 * 1024;
pub const ACCOUNT_PICTURE_PIXELS: u32 = 256;
const ACCOUNT_PICTURE_JPEG_QUALITY: u8 = 88;

pub fn encode_account_picture_jpeg(
    image: &DynamicImage,
) -> Result<Option<Vec<u8>>, image::ImageError> {
    let rgb = image.to_rgb8();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, ACCOUNT_PICTURE_JPEG_QUALITY).write_image(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok((bytes.len() <= MAX_ACCOUNT_PICTURE_BYTES).then_some(bytes))
}

pub fn account_picture_jpeg_is_valid(bytes: &[u8]) -> bool {
    if bytes.is_empty() || bytes.len() > MAX_ACCOUNT_PICTURE_BYTES {
        return false;
    }
    let Ok(decoder) = JpegDecoder::new(Cursor::new(bytes)) else {
        return false;
    };
    decoder.dimensions() == (ACCOUNT_PICTURE_PIXELS, ACCOUNT_PICTURE_PIXELS)
        && DynamicImage::from_decoder(decoder).is_ok()
}
