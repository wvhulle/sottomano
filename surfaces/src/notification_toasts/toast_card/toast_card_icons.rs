use std::path::{Path, PathBuf};

use iced::{Color, Element, widget::container};
use sottomano_system_readings::{
    desktop_notifications::{
        notification_data::{DesktopEntryHint, NotificationData},
        notification_image_policy::ImageRole,
        spec_hints::{IconReference, SpecAppIcon, SpecImage},
    },
    theme_icons::icon_requests::{
        IconRequest, app_icon_request, notification_file_icon_request,
        notification_image_icon_request,
    },
};
use sottomano_toml_config::Config;

use crate::{
    glyph_icons::icon_glyph::IconGlyph,
    icon_catalog::{
        drawable_icon_catalog::{IconCatalog, IconLookup},
        icon_handle::IconHandle,
    },
    notification_toasts::toast_messages::NotificationMessage,
};

pub(super) const TOAST_IMAGE_SIZE_PX: f32 = 44.0;

#[derive(Debug, Clone)]
pub enum CardIcon {
    Handle(IconHandle),
    IconGlyph(IconGlyph),
    Themed(IconRequest),
}

impl CardIcon {
    #[must_use]
    pub fn icon_request(&self) -> Option<&IconRequest> {
        match self {
            CardIcon::Themed(request) => Some(request),
            CardIcon::Handle(_) | CardIcon::IconGlyph(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum CardImage {
    Preview { icon: CardIcon, file: PathBuf },
    Icon(CardIcon),
    Imageless,
}

#[derive(Debug, Clone)]
pub enum HeaderIcon {
    Shown(CardIcon),
    Unknown,
}

impl CardImage {
    fn referenced(icon_reference: &IconReference, image_role: ImageRole) -> Self {
        match icon_reference {
            IconReference::ThemeName(icon_name) => {
                Self::Icon(CardIcon::Themed(notification_image_icon_request(icon_name)))
            }
            IconReference::FileUri(image_path) => match image_role {
                ImageRole::Picture => Self::Preview {
                    icon: CardIcon::Handle(IconHandle::at(image_path)),
                    file: image_path.clone(),
                },
                ImageRole::Icon => {
                    Self::Icon(CardIcon::Themed(notification_file_icon_request(image_path)))
                }
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct CardIcons {
    pub image: CardImage,
    pub header_icon: HeaderIcon,
}

impl CardIcons {
    pub fn previewed_file(&self) -> Option<&Path> {
        match &self.image {
            CardImage::Preview { file, .. } => Some(file),
            CardImage::Icon(_) | CardImage::Imageless => None,
        }
    }
}

impl From<IconGlyph> for CardIcons {
    fn from(glyph: IconGlyph) -> Self {
        Self {
            image: CardImage::Imageless,
            header_icon: HeaderIcon::Shown(CardIcon::IconGlyph(glyph)),
        }
    }
}

#[must_use]
pub fn resolve_icons(data: &NotificationData) -> CardIcons {
    let image = match &data.image {
        SpecImage::ImageData(pixels) | SpecImage::LegacyIconData(pixels) => {
            CardImage::Icon(CardIcon::Handle(IconHandle::from(pixels.as_ref())))
        }
        SpecImage::ImagePath(icon_reference) => {
            CardImage::referenced(icon_reference, data.image_role)
        }
        SpecImage::AppIcon(icon_reference) => {
            match CardImage::referenced(icon_reference, data.image_role) {
                CardImage::Icon(app_icon) => {
                    return CardIcons {
                        image: CardImage::Imageless,
                        header_icon: HeaderIcon::Shown(app_icon),
                    };
                }
                picture => picture,
            }
        }
        SpecImage::Absent => CardImage::Imageless,
    };
    let given_icon_name = match &data.app_icon {
        SpecAppIcon::Given(IconReference::ThemeName(icon_name)) => Some(icon_name.as_str()),
        SpecAppIcon::Given(IconReference::FileUri(_)) | SpecAppIcon::Absent => None,
    };
    let desktop_entry = match &data.desktop_entry {
        DesktopEntryHint::Entry(entry) => Some(entry.as_str()),
        DesktopEntryHint::Unhinted => None,
    };
    if let Some(app_id) = given_icon_name.or(desktop_entry) {
        return CardIcons {
            image,
            header_icon: HeaderIcon::Shown(CardIcon::Themed(app_icon_request(app_id))),
        };
    }
    match image {
        CardImage::Icon(CardIcon::Themed(named_icon))
            if matches!(
                &data.image,
                SpecImage::ImagePath(IconReference::ThemeName(_))
            ) =>
        {
            CardIcons {
                image: CardImage::Imageless,
                header_icon: HeaderIcon::Shown(CardIcon::Themed(named_icon)),
            }
        }
        image => CardIcons {
            image,
            header_icon: HeaderIcon::Unknown,
        },
    }
}

pub(super) fn preview_widget<'view>(
    icon: &CardIcon,
    icon_catalog: &IconCatalog,
    config: &Config,
    max_height: f32,
    reveal: f32,
    text: Color,
) -> Element<'view, NotificationMessage> {
    let preview: Element<'view, NotificationMessage> = match icon {
        CardIcon::Handle(handle) => handle.scaled_down(),
        CardIcon::IconGlyph(glyph) => glyph.view(max_height, move |_| text.scale_alpha(reveal)),
        CardIcon::Themed(request) => match icon_catalog.drawable_icon(request) {
            IconLookup::Drawable(drawable_icon) => drawable_icon.handle.scaled_down(),
            missing_or_pending => missing_or_pending.view(max_height, config),
        },
    };
    container(preview).max_height(max_height).into()
}

pub(super) fn icon_widget<'view>(
    icon: &CardIcon,
    icon_catalog: &IconCatalog,
    config: &Config,
    size: f32,
    reveal: f32,
    text: Color,
) -> Element<'view, NotificationMessage> {
    match icon {
        CardIcon::IconGlyph(glyph) => glyph.view(size, move |_| text.scale_alpha(reveal)),
        CardIcon::Handle(handle) => handle.view(size),
        CardIcon::Themed(request) => icon_catalog.drawable_icon(request).view(size, config),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named_image_toast(app_icon: SpecAppIcon) -> NotificationData {
        NotificationData {
            image: SpecImage::ImagePath(IconReference::ThemeName("firefox".to_owned())),
            app_icon,
            ..NotificationData::default()
        }
    }

    #[test]
    fn a_named_image_without_an_app_icon_moves_to_the_header() {
        let icons = resolve_icons(&named_image_toast(SpecAppIcon::Absent));
        assert!(matches!(icons.image, CardImage::Imageless));
        assert!(matches!(icons.header_icon, HeaderIcon::Shown(_)));
    }

    #[test]
    fn a_named_image_beside_an_app_icon_stays_an_image() {
        let icons = resolve_icons(&named_image_toast(SpecAppIcon::Given(
            IconReference::ThemeName("chat".to_owned()),
        )));
        assert!(matches!(icons.image, CardImage::Icon(_)));
        assert!(matches!(icons.header_icon, HeaderIcon::Shown(_)));
    }
}
