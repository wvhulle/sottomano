use iced::Element;
use sottomano_app_integration::{
    browser::firefox::{
        firefox_tabs::{BrowsingPrivacy, FirefoxTab},
        tab_details::CaptureDevice,
    },
    window_caption::WindowCaption,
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
    fn shown_firefox_tab(&self) -> Option<&FirefoxTab> {
        let WindowCaption::FirefoxTab { tab: page, .. } = &self.window_entry.caption else {
            return None;
        };
        Some(page)
    }

    pub(super) fn private_window_glyph<'view>(
        &self,
    ) -> Option<Element<'view, WindowListInteraction>> {
        let firefox_tab = self.shown_firefox_tab()?;
        if firefox_tab.privacy != BrowsingPrivacy::Private {
            return None;
        }
        Some(IconGlyph::from(Phosphor::Detective(Weight::Regular)).view(
            self.slot_context.config.theme.font.icon_size_px,
            glyph_color(StatusLook::default(), self.opacity, self.slot_backdrop()),
        ))
    }

    pub(super) fn capture_glyphs<'view>(&self) -> Vec<Element<'view, WindowListInteraction>> {
        let warning_look = StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        };
        self.extras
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
