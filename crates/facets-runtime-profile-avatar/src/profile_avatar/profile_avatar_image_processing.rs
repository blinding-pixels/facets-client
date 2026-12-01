use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::{
    codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, GenericImageView, ImageDecoder,
    ImageEncoder, ImageReader,
};
use std::io::Cursor;

use super::runtime_facade::RuntimeProfileAvatarCrop;

const AVATAR_PREVIEW_MAX_PIXELS: u32 = 1_600;

pub(super) fn decode_oriented_image(
    bytes: &[u8],
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<(DynamicImage, String), ()> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_FORMAT_GUESS,
                crate::IoFailureSite::AvatarImageFormatGuessIo.class(error.kind()),
                true,
            );
        })?;
    let format = reader.format().ok_or(())?;
    let media_type = match format {
        image::ImageFormat::Jpeg => "image/jpeg",
        image::ImageFormat::Png => "image/png",
        image::ImageFormat::WebP => "image/webp",
        _ => return Err(()),
    };
    let mut decoder = reader.into_decoder().map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
            crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_DECODER_CREATE,
            facets_runtime_foundation::ImageFailureSite::AvatarImageDecoderCreate
                .class(crate::IoFailureSite::AvatarImageDecoderCreateIo, &error),
            true,
        );
    })?;
    if decoder.total_bytes() > 256 * 1024 * 1024 {
        return Err(());
    }
    let orientation = decoder
        .orientation()
        .inspect_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_ORIENTATION_READ,
                facets_runtime_foundation::ImageFailureSite::AvatarImageOrientationRead
                    .class(crate::IoFailureSite::AvatarImageOrientationReadIo, error),
                true,
            );
        })
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
            crate::RuntimeDiagnosticErrorClass::AVATAR_IMAGE_PIXELS_DECODE,
            facets_runtime_foundation::ImageFailureSite::AvatarImagePixelsDecode
                .class(crate::IoFailureSite::AvatarImagePixelsDecodeIo, &error),
            true,
        );
    })?;
    image.apply_orientation(orientation);
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 || width > 16_384 || height > 16_384 {
        return Err(());
    }
    Ok((image, media_type.to_string()))
}

pub(super) fn preview_image(image: &DynamicImage) -> DynamicImage {
    let (width, height) = image.dimensions();
    if width <= AVATAR_PREVIEW_MAX_PIXELS && height <= AVATAR_PREVIEW_MAX_PIXELS {
        return image.clone();
    }
    image.resize(
        AVATAR_PREVIEW_MAX_PIXELS,
        AVATAR_PREVIEW_MAX_PIXELS,
        FilterType::Triangle,
    )
}

pub(super) fn normalize_avatar(
    image: &DynamicImage,
    crop: RuntimeProfileAvatarCrop,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, ()> {
    if !valid_crop(crop) {
        return Err(());
    }
    let (width, height) = image.dimensions();
    let x = scaled_bps(width, crop.x_bps);
    let y = scaled_bps(height, crop.y_bps);
    let size = scaled_bps(width.min(height), crop.size_bps).max(1);
    if x.saturating_add(size) > width || y.saturating_add(size) > height {
        return Err(());
    }
    let cropped = image.crop_imm(x, y, size, size).resize_exact(
        facets_sync::account_picture::ACCOUNT_PICTURE_PIXELS,
        facets_sync::account_picture::ACCOUNT_PICTURE_PIXELS,
        FilterType::Lanczos3,
    );
    facets_sync::account_picture::encode_account_picture_jpeg(&cropped)
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_ACCOUNT_PICTURE_JPEG_ENCODE,
                facets_runtime_foundation::ImageFailureSite::AvatarPreviewJpegEncode
                    .class(crate::IoFailureSite::AvatarPreviewJpegEncodeIo, &error),
                true,
            );
        })?
        .ok_or(())
}

pub(super) fn encode_jpeg(
    image: &DynamicImage,
    quality: u8,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, ()> {
    let rgb = image.to_rgb8();
    let mut bytes = Vec::new();
    JpegEncoder::new_with_quality(&mut bytes, quality)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROFILE_AVATAR_STATUS,
                crate::RuntimeDiagnosticErrorClass::AVATAR_PREVIEW_JPEG_ENCODE,
                facets_runtime_foundation::ImageFailureSite::AvatarPreviewJpegEncode
                    .class(crate::IoFailureSite::AvatarPreviewJpegEncodeIo, &error),
                true,
            );
        })?;
    Ok(bytes)
}

pub(super) fn valid_crop(crop: RuntimeProfileAvatarCrop) -> bool {
    crop.size_bps > 0 && crop.x_bps <= 10_000 && crop.y_bps <= 10_000 && crop.size_bps <= 10_000
}

pub fn jpeg_data_url(bytes: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", BASE64.encode(bytes))
}

fn scaled_bps(value: u32, bps: u16) -> u32 {
    ((u64::from(value) * u64::from(bps)) / 10_000) as u32
}
