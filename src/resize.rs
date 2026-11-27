//! The Resize and Create Live Photo buttons of the private-chat menu: the image behind the menu is cut to the size
//! asked for and the menu message becomes that photo.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{DynamicImage, ImageError, ImageReader, Limits, RgbImage};
use vaegram::prelude::*;
use vaegram::types::{FileSource, Media, Upload};

use crate::core::private::{self, Size};

/// The largest file taken in, in bytes.
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;
/// The largest width or height taken in, in pixels.
pub const MAX_SIDE: u32 = 10_000;
/// Telegram refuses a photo whose width plus height is above this.
const MAX_SIDE_SUM: f64 = 10_000.0;
/// The most pixels an output may have, so a ratio on a huge image stays in memory.
const MAX_OUTPUT_PIXELS: f64 = 25_000_000.0;
const JPEG_QUALITY: u8 = 90;
const MAX_LIVE_SECONDS: i32 = 10;
const MAX_LIVE_BYTES: i64 = 10 * 1024 * 1024;
const PROMPT_HEAD: &str = "\u{1f4f8} Static photo received!";
const GONE: &str = "The original message is gone.";

/// Why an image could not be resized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The file is above [`MAX_BYTES`].
    FileTooLarge,
    /// The image is wider or taller than [`MAX_SIDE`].
    ImageTooLarge,
    /// The file is not an image this bot reads (JPEG, PNG or WebP).
    Unsupported,
    /// Decoding or encoding went wrong.
    Failed,
}

impl Failure {
    /// A short reason for the user, within an alert's 200 characters.
    pub fn reason(self) -> &'static str {
        match self {
            Failure::FileTooLarge => "The file is too large: 20 MB at most.",
            Failure::ImageTooLarge => "The image is too large: 10000 pixels on a side at most.",
            Failure::Unsupported => "I can only resize JPEG, PNG and WebP images.",
            Failure::Failed => "Could not resize this image.",
        }
    }
}

/// The region of a `source` image to keep so that it has the aspect of `target`: as large as fits, centred.
/// Returns `(x, y, width, height)`.
pub fn crop_box(source: (u32, u32), target: (u32, u32)) -> (u32, u32, u32, u32) {
    let (sw, sh) = (u64::from(source.0.max(1)), u64::from(source.1.max(1)));
    let (tw, th) = (u64::from(target.0.max(1)), u64::from(target.1.max(1)));
    let (cw, ch) = if sw * th > sh * tw {
        (((sh * tw + th / 2) / th).clamp(1, sw), sh)
    } else {
        (sw, ((sw * th + tw / 2) / tw).clamp(1, sh))
    };
    let narrow = |value: u64| u32::try_from(value).unwrap_or(u32::MAX);
    (narrow((sw - cw) / 2), narrow((sh - ch) / 2), narrow(cw), narrow(ch))
}

/// An output size scaled down, keeping its aspect, until Telegram takes it as a photo and it fits in memory.
/// Each side is at least 1.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn clamp_output(size: (u32, u32)) -> (u32, u32) {
    let (width, height) = (size.0.max(1), size.1.max(1));
    let (w, h) = (f64::from(width), f64::from(height));
    let scale = (MAX_SIDE_SUM / (w + h)).min((MAX_OUTPUT_PIXELS / (w * h)).sqrt());
    if scale >= 1.0 {
        return (width, height);
    }
    (((w * scale).floor() as u32).max(1), ((h * scale).floor() as u32).max(1))
}

/// Draws a picture with an alpha channel on white.
fn flatten(image: DynamicImage) -> RgbImage {
    if !image.color().has_alpha() {
        return image.into_rgb8();
    }
    let rgba = image.into_rgba8();
    let mut out = RgbImage::new(rgba.width(), rgba.height());
    for (from, to) in rgba.pixels().zip(out.pixels_mut()) {
        let alpha = u16::from(from[3]);
        for channel in 0..3 {
            let mixed = (u16::from(from[channel]) * alpha + 255 * (255 - alpha) + 127) / 255;
            to[channel] = u8::try_from(mixed).unwrap_or(u8::MAX);
        }
    }
    out
}

fn failure(error: &ImageError) -> Failure {
    match error {
        ImageError::Limits(_) => Failure::ImageTooLarge,
        _ => Failure::Unsupported,
    }
}

/// Cuts the image in `bytes` to the size `size` asks for and returns it as a JPEG.
///
/// The target comes from [`private::target`]; the image is centre-cropped to the target's aspect and scaled to it.
/// Transparency is drawn on white.
pub fn render(bytes: &[u8], size: Size) -> Result<Vec<u8>, Failure> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err(Failure::FileTooLarge);
    }
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|_| Failure::Unsupported)?;
    let mut limits = Limits::no_limits();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let (cropped, width, height) = {
        let image = reader.decode().map_err(|e| failure(&e))?;
        let (source_width, source_height) = (image.width(), image.height());
        let (width, height) = clamp_output(private::target(size, source_width, source_height));
        let (x, y, w, h) = crop_box((source_width, source_height), (width, height));
        (flatten(image.crop_imm(x, y, w, h)), width, height)
    };
    let scaled = if cropped.dimensions() == (width, height) {
        cropped
    } else {
        imageops::resize(&cropped, width, height, FilterType::Lanczos3)
    };
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY).encode_image(&scaled).map_err(|_| Failure::Failed)?;
    Ok(out)
}

async fn refuse(query: &CallbackQuery, reason: &str) -> Result<()> {
    query.answer().text(reason).alert().await
}

/// The message the menu replies to.
async fn source(query: &CallbackQuery) -> Result<Option<Message>> {
    match query.message().await? {
        Some(menu) => menu.reply_to_message().await,
        None => Ok(None),
    }
}

/// The declared size of a photo or of a document that is an image.
fn image_size(message: &Message) -> Option<i64> {
    match message.media.as_ref()? {
        Media::Photo(photo) => Some(photo.file_size),
        Media::Document(document) if document.mime_type.starts_with("image/") => Some(document.file_size),
        _ => None,
    }
}

/// Replaces the menu message with the image it replies to, cut to `size`. A problem is shown as an alert.
pub async fn resize(query: &CallbackQuery, size: Size) -> Result<()> {
    let Some(source) = source(query).await? else { return refuse(query, GONE).await };
    let Some(declared) = image_size(&source) else { return refuse(query, Failure::Unsupported.reason()).await };
    if u64::try_from(declared).is_ok_and(|bytes| bytes > MAX_BYTES) {
        return refuse(query, Failure::FileTooLarge.reason()).await;
    }
    let Ok(bytes) = source.download().limit(MAX_BYTES + 1).await else {
        return refuse(query, "Could not download the file.").await;
    };
    let rendered = tokio::task::spawn_blocking(move || render(&bytes, size)).await.unwrap_or(Err(Failure::Failed));
    let jpeg = match rendered {
        Ok(jpeg) => jpeg,
        Err(failure) => return refuse(query, failure.reason()).await,
    };
    if let Err(error) = query.edit_message_media(InputMedia::photo(Upload::bytes("resized.jpg", &jpeg))).await {
        refuse(query, "Could not replace the message.").await.ok();
        return Err(error);
    }
    query.answer().await.ok();
    Ok(())
}

/// Replaces the menu message with a request to reply with the video of a live photo, sent as a reply to the photo.
pub async fn live_prompt(query: &CallbackQuery) -> Result<()> {
    let Some(photo) = source(query).await? else { return refuse(query, GONE).await };
    if !matches!(photo.media, Some(Media::Photo(_))) {
        return refuse(query, "A live photo needs a photo.").await;
    }
    query.answer().await?;
    query.delete_message().await?;
    let text = Text::new()
        .plain(format!("{PROMPT_HEAD}\n\nTo generate your Live Photo, please "))
        .bold("reply directly to this message")
        .plain(" with your Video.");
    photo.reply(text).reply_markup(ForceReply::new()).await?;
    Ok(())
}

/// The video a user replied with: its file, its length in seconds (0 when unknown) and its size in bytes.
fn clip(message: &Message) -> Option<(FileSource<'static>, i32, i64)> {
    match message.media.as_ref()? {
        Media::Video(video) => Some((FileSource::from(video), video.duration, video.file_size)),
        Media::Animation(animation) => Some((FileSource::from(animation), animation.duration, animation.file_size)),
        Media::Document(document) if document.mime_type.starts_with("video/") => {
            Some((FileSource::from(document), 0, document.file_size))
        }
        _ => None,
    }
}

/// Handles a reply to the live-photo request: sends the live photo made of the photo and the video. Returns `false`
/// when `message` is not such a reply.
pub async fn live_reply(message: &Message) -> Result<bool> {
    if message.reply_to_message_id.is_none() {
        return Ok(false);
    }
    let Some(prompt) = message.reply_to_message().await? else { return Ok(false) };
    if !prompt.from_user.as_ref().is_some_and(|user| user.is_bot) || !prompt.text().starts_with(PROMPT_HEAD) {
        return Ok(false);
    }
    let Some((video, seconds, bytes)) = clip(message) else {
        message.reply("Reply with a video.").await?;
        return Ok(true);
    };
    if seconds > MAX_LIVE_SECONDS {
        message.reply("The video must be at most 10 seconds long.").await?;
        return Ok(true);
    }
    if bytes > MAX_LIVE_BYTES {
        message.reply("The video must be at most 10 MB.").await?;
        return Ok(true);
    }
    let photo = prompt.reply_to_message().await?;
    let Some(Media::Photo(photo)) = photo.as_ref().and_then(|m| m.media.as_ref()) else {
        message.reply("The photo is gone.").await?;
        return Ok(true);
    };
    let sent =
        message.client().send_live_photo(message.chat.id, FileSource::from(photo), video).reply_to(message.id).await;
    if let Err(error) = sent {
        message.reply("Telegram could not make a live photo from this video.").await?;
        return Err(error);
    }
    Ok(true)
}
