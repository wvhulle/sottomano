use iced::Element;
use sottomano_app_integration::{
    browser::firefox::{
        page_details::CaptureDevice,
        page_reports::{BrowsingPrivacy, ReportedBrowserPage},
    },
    window_caption::{WindowCaption, WindowLabel},
};
use sottomano_toml_config::severity::Severity;

use super::{WindowSlot, glyph_color};
use crate::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::status_look::StatusLook,
    window_list::workspace_window_rows::WindowListInteraction,
};

fn capture_icon(device: CaptureDevice) -> Phosphor {
    match device {
        CaptureDevice::Camera => Phosphor::VideoCamera(Weight::Regular),
        CaptureDevice::Microphone => Phosphor::Microphone(Weight::Regular),
        CaptureDevice::Screen => Phosphor::Monitor(Weight::Regular),
    }
}

impl WindowSlot<'_> {
    fn reported_browser_page(&self) -> Option<&ReportedBrowserPage> {
        let WindowCaption::Labelled(WindowLabel::FirefoxTab { page, .. }) =
            &self.window_entry.caption
        else {
            return None;
        };
        Some(page)
    }

    pub(super) fn private_window_glyph<'view>(
        &self,
    ) -> Option<Element<'view, WindowListInteraction>> {
        let reported_page = self.reported_browser_page()?;
        if reported_page.privacy != BrowsingPrivacy::Private {
            return None;
        }
        Some(IconGlyph::from(Phosphor::Detective(Weight::Regular)).view(
            self.slot_context.config.theme.font.icon_size_px,
            glyph_color(StatusLook::default(), self.opacity, self.slot_backdrop()),
        ))
    }

    pub(super) fn capture_glyphs<'view>(&self) -> Vec<Element<'view, WindowListInteraction>> {
        let Some(reported_page) = self.reported_browser_page() else {
            return Vec::new();
        };
        let warning_look = StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        };
        reported_page
            .captures
            .capturing_devices()
            .into_iter()
            .map(|device| {
                IconGlyph::from(capture_icon(device)).view(
                    self.slot_context.config.theme.font.icon_size_px,
                    glyph_color(warning_look, self.opacity, self.slot_backdrop()),
                )
            })
            .collect()
    }
}
