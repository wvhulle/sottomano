use std::{
    ffi::{CStr, CString},
    io::Cursor,
};

use image::ImageReader;

use super::{
    copied_text_kind::{CopiedTextKind, classify_copied_text},
    secret_text::{CopiedSecret, SecretText},
};

pub(super) const PASSWORD_MANAGER_HINT_MIME_TYPE: &CStr = c"x-kde-passwordManagerHint";
pub(super) const PASSWORD_MANAGER_SECRET_HINT: &[u8] = b"secret";

const PLAIN_TEXT_MIME_TYPES: [&[u8]; 5] = [
    b"text/plain;charset=utf-8",
    b"text/plain",
    b"UTF8_STRING",
    b"STRING",
    b"TEXT",
];
const IMAGE_MIME_TYPE_PREFIX: &[u8] = b"image/";

#[derive(Debug, Clone)]
pub(super) struct ReadFormat {
    pub(super) mime_type: CString,
    pub(super) content: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CopiedSelection {
    Text {
        text: String,
        kind: CopiedTextKind,
    },
    Image {
        mime_type: String,
        pixel_extent: PixelExtent,
    },
    Unpreviewed {
        mime_types: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelExtent {
    pub width: u32,
    pub height: u32,
}

fn encoded_image_extent(format: &ReadFormat) -> Option<PixelExtent> {
    let measured = ImageReader::new(Cursor::new(format.content.as_slice()))
        .with_guessed_format()
        .map_err(image::ImageError::IoError)
        .and_then(ImageReader::into_dimensions);
    match measured {
        Ok((width, height)) => Some(PixelExtent { width, height }),
        Err(header_failure) => {
            tracing::debug!(
                mime_type = %mime_type_text(&format.mime_type),
                error = %header_failure,
                "copied image has no readable header"
            );
            None
        }
    }
}

fn mime_type_text(mime_type: &CString) -> String {
    mime_type.to_string_lossy().into_owned()
}

fn offers_image(mime_type: &CString) -> bool {
    mime_type.as_bytes().starts_with(IMAGE_MIME_TYPE_PREFIX)
}

pub(super) fn previewed_mime_types(offered: &[CString]) -> Vec<CString> {
    let plain_text = PLAIN_TEXT_MIME_TYPES.iter().find_map(|text_mime_type| {
        offered
            .iter()
            .find(|mime_type| mime_type.as_bytes() == *text_mime_type)
    });
    plain_text
        .or_else(|| offered.iter().find(|mime_type| offers_image(mime_type)))
        .into_iter()
        .cloned()
        .collect()
}

fn read_plain_text(read_formats: &[ReadFormat]) -> Option<String> {
    read_formats
        .iter()
        .filter(|format| !offers_image(&format.mime_type))
        .find_map(|format| match str::from_utf8(&format.content) {
            Ok(text) => Some(text.to_owned()),
            Err(utf8_failure) => {
                tracing::debug!(
                    mime_type = %mime_type_text(&format.mime_type),
                    error = %utf8_failure,
                    "copied text is not utf-8"
                );
                None
            }
        })
}

impl From<&[ReadFormat]> for CopiedSecret {
    fn from(read_formats: &[ReadFormat]) -> Self {
        read_plain_text(read_formats).map_or(CopiedSecret::NotText, |text| {
            CopiedSecret::Text(SecretText::from(text))
        })
    }
}

impl CopiedSelection {
    pub(super) fn previewing(read_formats: &[ReadFormat], offered: &[CString]) -> Self {
        if let Some(text) = read_plain_text(read_formats) {
            return CopiedSelection::Text {
                kind: classify_copied_text(&text),
                text,
            };
        }
        let image = read_formats
            .iter()
            .filter(|format| offers_image(&format.mime_type))
            .find_map(|format| {
                Some(CopiedSelection::Image {
                    mime_type: mime_type_text(&format.mime_type),
                    pixel_extent: encoded_image_extent(format)?,
                })
            });
        match image {
            Some(copied_image) => copied_image,
            None => CopiedSelection::Unpreviewed {
                mime_types: offered.iter().map(mime_type_text).collect(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mime_type(name: &str) -> CString {
        CString::new(name).unwrap()
    }

    fn read_format(name: &str, content: &[u8]) -> ReadFormat {
        ReadFormat {
            mime_type: mime_type(name),
            content: content.to_vec(),
        }
    }

    #[test]
    fn plain_text_is_read_in_preference_to_an_image_rendering() {
        let offered = [mime_type("image/png"), mime_type("text/plain")];
        assert_eq!(previewed_mime_types(&offered), [mime_type("text/plain")]);
        assert_eq!(
            CopiedSelection::previewing(&[read_format("text/plain", b"A1")], &offered),
            CopiedSelection::Text {
                text: "A1".to_owned(),
                kind: CopiedTextKind::Plain,
            }
        );
    }

    #[test]
    fn an_image_without_a_readable_header_is_unpreviewed() {
        let offered = [mime_type("text/html"), mime_type("image/png")];
        assert_eq!(previewed_mime_types(&offered), [mime_type("image/png")]);
        assert_eq!(
            CopiedSelection::previewing(&[read_format("image/png", b"\x89PNG")], &offered),
            CopiedSelection::Unpreviewed {
                mime_types: vec!["text/html".to_owned(), "image/png".to_owned()],
            }
        );
    }

    #[test]
    fn a_hinted_copy_without_text_is_a_secret_that_is_not_text() {
        assert_eq!(
            CopiedSecret::from([read_format("image/png", b"\x89PNG")].as_slice()),
            CopiedSecret::NotText
        );
        assert_eq!(
            CopiedSecret::from([read_format("text/plain", b"hunter2")].as_slice()),
            CopiedSecret::Text(SecretText::from("hunter2".to_owned()))
        );
    }

    #[test]
    fn other_formats_are_listed_without_being_read() {
        let offered = [mime_type("application/x-kicad-footprint")];
        assert!(previewed_mime_types(&offered).is_empty());
        assert_eq!(
            CopiedSelection::previewing(&[], &offered),
            CopiedSelection::Unpreviewed {
                mime_types: vec!["application/x-kicad-footprint".to_owned()],
            }
        );
    }
}
