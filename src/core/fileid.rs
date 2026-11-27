//! Bot API `file_id` and `file_unique_id` strings, read byte for byte the way `dcdunkan/deno-tg-file-id` reads
//! them, quirks included, and printed as that library's decoded objects.
//!
//! An id is base64url of zero run-length encoded bytes. The reader keeps the library's behaviour: characters
//! outside the base64 alphabets are dropped, the version byte is not checked, the photo tail is read from the bytes
//! after the access hash with the trailing version bytes still in place, and a read past the end fails the decode.

/// Kind names by type id; ids from 18 on have no name.
const TYPES: [&str; 18] = [
    "thumbnail",
    "profile_photo",
    "photo",
    "voice",
    "video",
    "document",
    "encrypted",
    "temp",
    "sticker",
    "audio",
    "animation",
    "encrypted_thumbnail",
    "wallpaper",
    "video_note",
    "secure_raw",
    "secure",
    "background",
    "size",
];
const UNIQUE_TYPES: [&str; 6] = ["web", "photo", "document", "secure", "encrypted", "temp"];
const FILE_REFERENCE_FLAG: u32 = 1 << 25;
const WEB_LOCATION_FLAG: u32 = 1 << 24;
const FLAGS: i32 = (1 << 25) | (1 << 24);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileId {
    pub version: u8,
    /// The byte before the version when the version is 4, else 0.
    pub sub_version: u8,
    /// The type with both flags cleared, as a signed 32-bit number.
    pub type_id: i32,
    pub dc_id: u32,
    pub has_reference: bool,
    pub has_web_location: bool,
    /// The kind name; a thumbnail source replaces it with the thumbnail's kind.
    pub file_type: Option<&'static str>,
    pub file_reference: Option<Vec<u8>>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Web {
        url: String,
        access_hash: i64,
    },
    /// `photo` is read for type ids up to 2.
    Remote {
        id: i64,
        access_hash: i64,
        photo: Option<PhotoTail>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhotoTail {
    pub volume_id: i64,
    /// Read only when the version is 4 or more, else 0.
    pub size_source: u32,
    pub source: Source,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Legacy {
        secret: i64,
        local_id: i32,
    },
    Thumbnail {
        type_id: u32,
        thumbnail_type: String,
        local_id: i32,
    },
    DialogPhoto {
        big: bool,
        dialog_id: i64,
        dialog_access_hash: i64,
        local_id: i32,
    },
    StickerSetThumbnail {
        set_id: i64,
        set_access_hash: i64,
        local_id: i32,
    },
    /// A source number the library does not know: nothing more is read.
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileUniqueId {
    pub type_id: u32,
    /// The kind name.
    pub kind: &'static str,
    pub location: UniqueLocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UniqueLocation {
    Web(String),
    Photo { volume_id: i64, local_id: u32 },
    Id(i64),
}

/// Reads a `file_id`; `None` where the library throws.
pub fn decode_file_id(text: &str) -> Option<FileId> {
    let bytes = unpack(text)?;
    let version = *bytes.last()?;
    let sub_version = if version == 4 { *bytes.get(bytes.len().checked_sub(2)?)? } else { 0 };
    let raw = u32_at(&bytes, 0)?;
    let dc_id = u32_at(&bytes, 4)?;
    let has_reference = raw & FILE_REFERENCE_FLAG != 0;
    let has_web_location = raw & WEB_LOCATION_FLAG != 0;
    let type_id = i32::from_le_bytes(raw.to_le_bytes()) & !FLAGS;
    let mut file_type = name(type_id);
    let mut data = &bytes[8..];
    let file_reference = if has_reference {
        let (reference, rest) = tl_string(data)?;
        data = rest;
        Some(reference.to_vec())
    } else {
        None
    };
    if has_web_location {
        let (url, _) = tl_string(data)?;
        let url = String::from_utf8_lossy(url).into_owned();
        let access_hash = i64_at(data, 8)?;
        let location = Location::Web { url, access_hash };
        return Some(FileId {
            version,
            sub_version,
            type_id,
            dc_id,
            has_reference,
            has_web_location,
            file_type,
            file_reference,
            location,
        });
    }
    let id = i64_at(data, 0)?;
    let access_hash = i64_at(data, 8)?;
    let data = &data[16..];
    let photo = if type_id <= 2 {
        let volume_id = i64_at(data, 0)?;
        let size_source = if version >= 4 { u32_at(data, 8)? } else { 0 };
        let source = match size_source {
            0 => Source::Legacy { secret: i64_at(data, 12)?, local_id: i32_at(data, 20)? },
            1 => {
                let thumb = u32_at(data, 12)?;
                file_type = usize::try_from(thumb).ok().and_then(|i| TYPES.get(i)).copied();
                let letters = data.get(16..data.len().min(20)).unwrap_or_default();
                let thumbnail_type = String::from_utf8_lossy(letters).replace('\0', "");
                Source::Thumbnail { type_id: thumb, thumbnail_type, local_id: i32_at(data, 20)? }
            }
            2 | 3 => Source::DialogPhoto {
                big: size_source == 3,
                dialog_id: i64_at(data, 12)?,
                dialog_access_hash: i64_at(data, 20)?,
                local_id: i32_at(data, 28)?,
            },
            4 => Source::StickerSetThumbnail {
                set_id: i64_at(data, 12)?,
                set_access_hash: i64_at(data, 20)?,
                local_id: i32_at(data, 28)?,
            },
            _ => Source::Other,
        };
        Some(PhotoTail { volume_id, size_source, source })
    } else {
        None
    };
    Some(FileId {
        version,
        sub_version,
        type_id,
        dc_id,
        has_reference,
        has_web_location,
        file_type,
        file_reference,
        location: Location::Remote { id, access_hash, photo },
    })
}

/// Reads a `file_unique_id`; `None` where the library throws.
pub fn decode_file_unique_id(text: &str) -> Option<FileUniqueId> {
    let bytes = unpack(text)?;
    let type_id = u32_at(&bytes, 0)?;
    let kind = *UNIQUE_TYPES.get(usize::try_from(type_id).ok()?)?;
    let data = &bytes[4..];
    let location = if type_id == 0 {
        let url = if data.is_empty() { &[][..] } else { tl_string(data)?.0 };
        UniqueLocation::Web(String::from_utf8_lossy(url).into_owned())
    } else if data.len() == 12 {
        UniqueLocation::Photo { volume_id: i64_at(data, 0)?, local_id: u32_at(data, 8)? }
    } else {
        UniqueLocation::Id(i64_at(data, 0)?)
    };
    Some(FileUniqueId { type_id, kind, location })
}

impl FileId {
    /// The library's object as `JSON.stringify(object, null, 2)` writes it, big integers as `"…n"`, with the id
    /// itself appended as `FILE_ID`.
    pub fn json(&self, file_id: &str) -> String {
        let mut fields = vec![
            ("version", Json::Number(i64::from(self.version))),
            ("subVersion", Json::Number(i64::from(self.sub_version))),
            ("typeId", Json::Number(i64::from(self.type_id))),
            ("dcId", Json::Number(i64::from(self.dc_id))),
            ("hasReference", Json::Bool(self.has_reference)),
            ("hasWebLocation", Json::Bool(self.has_web_location)),
        ];
        if let Some(file_type) = self.file_type {
            fields.push(("fileType", Json::Text(file_type.to_owned())));
        }
        if let Some(reference) = &self.file_reference {
            fields.push(("fileReference", Json::Text(hex(reference))));
        }
        match &self.location {
            Location::Web { url, access_hash } => {
                fields.push(("url", Json::Text(url.clone())));
                fields.push(("access_hash", Json::Big(*access_hash)));
            }
            Location::Remote { id, access_hash, photo } => {
                fields.push(("id", Json::Big(*id)));
                fields.push(("access_hash", Json::Big(*access_hash)));
                if let Some(photo) = photo {
                    photo.fields(&mut fields);
                }
            }
        }
        fields.push(("FILE_ID", Json::Text(file_id.to_owned())));
        object(&fields)
    }
}

impl PhotoTail {
    fn fields(&self, fields: &mut Vec<(&'static str, Json)>) {
        fields.push(("volumeId", Json::Big(self.volume_id)));
        let secret = match self.source {
            Source::Legacy { secret, .. } => Json::Big(secret),
            _ => Json::Number(0),
        };
        fields.push(("secret", secret));
        fields.push(("photoSizeSource", Json::Number(i64::from(self.size_source))));
        match &self.source {
            Source::Legacy { local_id, .. } => fields.push(("localId", Json::Number(i64::from(*local_id)))),
            Source::Thumbnail { type_id, thumbnail_type, local_id } => {
                fields.push(("thumbTypeId", Json::Number(i64::from(*type_id))));
                fields.push(("thumbnailType", Json::Text(thumbnail_type.clone())));
                fields.push(("localId", Json::Number(i64::from(*local_id))));
            }
            Source::DialogPhoto { big, dialog_id, dialog_access_hash, local_id } => {
                fields.push(("photoSize", Json::Text(if *big { "big" } else { "small" }.to_owned())));
                fields.push(("dialogId", Json::Big(*dialog_id)));
                fields.push(("dialogAccessHash", Json::Big(*dialog_access_hash)));
                fields.push(("localId", Json::Number(i64::from(*local_id))));
            }
            Source::StickerSetThumbnail { set_id, set_access_hash, local_id } => {
                fields.push(("stickerSetId", Json::Big(*set_id)));
                fields.push(("stickerSetAccessHash", Json::Big(*set_access_hash)));
                fields.push(("localId", Json::Number(i64::from(*local_id))));
            }
            Source::Other => {}
        }
    }
}

impl FileUniqueId {
    /// The library's object as `JSON.stringify(object, null, 2)` writes it, with the id itself appended as
    /// `FILE_UNIQUE_ID`.
    pub fn json(&self, file_unique_id: &str) -> String {
        let mut fields =
            vec![("typeId", Json::Number(i64::from(self.type_id))), ("type", Json::Text(self.kind.to_owned()))];
        match &self.location {
            UniqueLocation::Web(url) => fields.push(("url", Json::Text(url.clone()))),
            UniqueLocation::Photo { volume_id, local_id } => {
                fields.push(("volumeId", Json::Big(*volume_id)));
                fields.push(("localId", Json::Number(i64::from(*local_id))));
            }
            UniqueLocation::Id(id) => fields.push(("id", Json::Big(*id))),
        }
        fields.push(("FILE_UNIQUE_ID", Json::Text(file_unique_id.to_owned())));
        object(&fields)
    }
}

/// A JSON value as the library's objects hold them: numbers, `BigInt`s, booleans and strings.
enum Json {
    Number(i64),
    Big(i64),
    Bool(bool),
    Text(String),
}

fn object(fields: &[(&str, Json)]) -> String {
    let mut out = String::from("{");
    for (i, (key, value)) in fields.iter().enumerate() {
        out.push_str(if i == 0 { "\n  " } else { ",\n  " });
        out.push_str(&quote(key));
        out.push_str(": ");
        match value {
            Json::Number(n) => out.push_str(&n.to_string()),
            Json::Big(n) => out.push_str(&quote(&format!("{n}n"))),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Text(text) => out.push_str(&quote(text)),
        }
    }
    out.push_str(if fields.is_empty() { "}" } else { "\n}" });
    out
}

fn quote(text: &str) -> String {
    serde_json::to_string(text).unwrap_or_default()
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(byte & 15)]));
    }
    out
}

fn name(type_id: i32) -> Option<&'static str> {
    usize::try_from(type_id).ok().and_then(|i| TYPES.get(i)).copied()
}

/// base64url, then zero run-length decoding.
fn unpack(text: &str) -> Option<Vec<u8>> {
    Some(zero_decode(&base64(text)?))
}

/// Decodes base64 as the library's Buffer does: everything from the first `=` on is cut, characters outside both
/// alphabets are dropped, fewer than two characters decode to nothing, and one character too many fails.
fn base64(text: &str) -> Option<Vec<u8>> {
    let head = text.split('=').next().unwrap_or_default();
    let digits: Vec<u8> = head
        .bytes()
        .filter_map(|c| match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        })
        .collect();
    if digits.len() < 2 {
        return Some(Vec::new());
    }
    if digits.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    let (mut bits, mut pending) = (0_u32, 0_u32);
    for digit in digits {
        bits = ((bits << 6) | u32::from(digit)) & 0xFFFF;
        pending += 6;
        if pending >= 8 {
            pending -= 8;
            out.push(((bits >> pending) & 0xFF).to_le_bytes()[0]);
        }
    }
    Some(out)
}

/// A zero byte followed by a count stands for that many zero bytes; a zero at the very end stays one zero.
fn zero_decode(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    let mut i = 0;
    while i < bytes.len() {
        match (bytes[i], bytes.get(i + 1)) {
            (0, Some(&count)) => {
                out.resize(out.len() + usize::from(count), 0);
                i += 2;
            }
            (byte, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}

/// A TL string as the library reads it, including its long-length quirk (the length is read from the marker byte
/// and the two bytes after it). Returns the string and the bytes after its padding.
fn tl_string(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let first = *data.first()?;
    let clamp = |at: usize| at.min(data.len());
    match first {
        255 => None,
        254 => {
            let byte = |i: usize| usize::from(data.get(i).copied().unwrap_or(0));
            let length = byte(0) | (byte(1) << 8) | (byte(2) << 16);
            let text = &data[clamp(4)..clamp(4 + length)];
            Some((text, &data[clamp(4 + length + (4 - length % 4) % 4)..]))
        }
        _ => {
            let length = usize::from(first);
            let text = &data[clamp(1)..clamp(1 + length)];
            Some((text, &data[clamp(1 + length + (4 - (length + 1) % 4) % 4)..]))
        }
    }
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn i32_at(data: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn i64_at(data: &[u8], at: usize) -> Option<i64> {
    Some(i64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}
