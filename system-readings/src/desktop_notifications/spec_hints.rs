use std::{collections::HashMap, path::PathBuf, str::FromStr, sync::Arc};

use image::RgbaImage;
use sottomano_toml_config::event_sounds::EventSound;
use url::Url;
use zbus::zvariant::OwnedValue;

use crate::{
    desktop_notifications::{
        spec_categories::NotificationCategory, spec_image_data::image_data_pixels,
    },
    non_empty_text::non_empty,
    system_protocol_clients::dbus_desktop_buses::prop,
};

const FILE_URI_PREFIX: &str = "file:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IconReference {
    FileUri(PathBuf),
    ThemeName(String),
}

#[derive(Debug, thiserror::Error)]
pub enum IconReferenceError {
    #[error("malformed file uri: {0}")]
    MalformedFileUri(#[from] url::ParseError),
    #[error("file uri {0} does not name a local path")]
    NotLocalPath(Url),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DeFactoPath {
    Absolute(PathBuf),
    NotAPath,
}

fn de_facto_absolute_path(reference_text: &str) -> DeFactoPath {
    if reference_text.starts_with('/') {
        DeFactoPath::Absolute(PathBuf::from(reference_text))
    } else {
        DeFactoPath::NotAPath
    }
}

impl FromStr for IconReference {
    type Err = IconReferenceError;

    fn from_str(reference_text: &str) -> Result<Self, Self::Err> {
        if let DeFactoPath::Absolute(icon_path) = de_facto_absolute_path(reference_text) {
            return Ok(IconReference::FileUri(icon_path));
        }
        if !reference_text.starts_with(FILE_URI_PREFIX) {
            return Ok(IconReference::ThemeName(reference_text.to_owned()));
        }
        let file_uri = Url::parse(reference_text)?;
        match file_uri.to_file_path() {
            Ok(icon_path) => Ok(IconReference::FileUri(icon_path)),
            Err(()) => Err(IconReferenceError::NotLocalPath(file_uri)),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub enum SpecImage {
    ImageData(Arc<RgbaImage>),
    ImagePath(IconReference),
    AppIcon(IconReference),
    LegacyIconData(Arc<RgbaImage>),
    #[default]
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SpecAppIcon {
    Given(IconReference),
    #[default]
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SoundRequest {
    Suppressed,
    File(PathBuf),
    ThemeName(String),
    #[default]
    Unspecified,
}

impl From<&EventSound> for SoundRequest {
    fn from(event_sound: &EventSound) -> Self {
        match event_sound {
            EventSound::Silent => SoundRequest::Suppressed,
            EventSound::Theme(sound_name) => SoundRequest::ThemeName(sound_name.clone()),
            EventSound::File(sound_file) => SoundRequest::File(sound_file.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Persistence {
    #[default]
    Retained,
    Transient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HintFlag {
    Set,
    Unset,
}

pub(super) fn hint_str(hints: &HashMap<String, OwnedValue>, key: &str) -> Option<String> {
    non_empty(prop::<String>(hints, key)?)
}

pub(super) fn hint_flag(hints: &HashMap<String, OwnedValue>, key: &str) -> HintFlag {
    match prop::<bool>(hints, key) {
        Some(true) => HintFlag::Set,
        Some(false) | None => HintFlag::Unset,
    }
}

fn icon_reference_hint(reference_text: &str, hint_name: &str) -> Option<IconReference> {
    reference_text
        .parse()
        .inspect_err(|reference_error| {
            tracing::warn!(
                hint = hint_name,
                error = %reference_error,
                "notifications: icon reference is unusable"
            );
        })
        .ok()
}

fn pixels_hint(hints: &HashMap<String, OwnedValue>, keys: &[&str]) -> Option<Arc<RgbaImage>> {
    keys.iter()
        .find_map(|key| hints.get(*key))
        .and_then(|value| image_data_pixels(value))
        .map(Arc::new)
}

#[must_use]
pub fn spec_app_icon(app_icon_text: &str) -> SpecAppIcon {
    match non_empty(app_icon_text.to_owned())
        .and_then(|reference_text| icon_reference_hint(&reference_text, "app_icon"))
    {
        Some(icon_reference) => SpecAppIcon::Given(icon_reference),
        None => SpecAppIcon::Absent,
    }
}

#[must_use]
pub fn spec_image(hints: &HashMap<String, OwnedValue>, app_icon: &SpecAppIcon) -> SpecImage {
    if let Some(pixels) = pixels_hint(hints, &["image-data", "image_data"]) {
        return SpecImage::ImageData(pixels);
    }
    let image_path = hint_str(hints, "image-path")
        .or_else(|| hint_str(hints, "image_path"))
        .and_then(|reference_text| icon_reference_hint(&reference_text, "image-path"));
    if let Some(icon_reference) = image_path {
        return SpecImage::ImagePath(icon_reference);
    }
    if let SpecAppIcon::Given(icon_reference) = app_icon {
        return SpecImage::AppIcon(icon_reference.clone());
    }
    match pixels_hint(hints, &["icon_data"]) {
        Some(pixels) => SpecImage::LegacyIconData(pixels),
        None => SpecImage::Absent,
    }
}

#[must_use]
pub fn sound_request(hints: &HashMap<String, OwnedValue>) -> SoundRequest {
    if hint_flag(hints, "suppress-sound") == HintFlag::Set {
        return SoundRequest::Suppressed;
    }
    if let Some(sound_file) = hint_str(hints, "sound-file") {
        return SoundRequest::File(PathBuf::from(sound_file));
    }
    match hint_str(hints, "sound-name") {
        Some(sound_name) => SoundRequest::ThemeName(sound_name),
        None => SoundRequest::Unspecified,
    }
}

#[must_use]
pub fn notification_category(hints: &HashMap<String, OwnedValue>) -> NotificationCategory {
    hint_str(hints, "category").map_or(NotificationCategory::Unspecified, |category_name| {
        NotificationCategory::from(category_name.as_str())
    })
}

#[must_use]
pub fn persistence(hints: &HashMap<String, OwnedValue>) -> Persistence {
    match hint_flag(hints, "transient") {
        HintFlag::Set => Persistence::Transient,
        HintFlag::Unset => Persistence::Retained,
    }
}
