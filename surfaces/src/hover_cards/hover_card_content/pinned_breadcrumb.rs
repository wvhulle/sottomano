use corredo::{popovers::anchor_marker, theming::text_color};
use iced::{
    Element, Length,
    alignment::Vertical,
    widget::{container, row, rule},
};

use super::HoverCardContent;
use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{PinnedBreadcrumb, PopupMessage},
    menu_handles::menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};

impl HoverCardContent<'_> {
    pub(super) fn breadcrumb_block(
        &self,
        breadcrumb: &PinnedBreadcrumb,
    ) -> Element<'static, PopupMessage> {
        let group_name = self.small_dim_text(breadcrumb.group_title.to_string());
        let pinned_entry = match &breadcrumb.pin.entry {
            GroupMenuPin::Group(_) => self.small_dim_text("whole group".to_owned()),
            GroupMenuPin::Item(indicator_key) => self.bold_title(&indicator_key.name),
        };
        let trail: Element<'static, PopupMessage> = row([
            group_name.into(),
            self.small_dim_text("\u{203a}".to_owned()).into(),
            pinned_entry.into(),
        ])
        .spacing(self.config.theme.spacing.item_gap)
        .align_y(Vertical::Center)
        .into();
        container(
            row([
                container(trail)
                    .padding(self.title_padding())
                    .width(Length::Fill)
                    .into(),
                self.pin_control((*breadcrumb.pin).clone()),
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center),
        )
        .padding(self.config.theme.spacing.surface_inset)
        .into()
    }

    pub(super) fn separator_rule(&self) -> Element<'static, PopupMessage> {
        rule::horizontal(self.config.theme.line_widths.outlines_and_dividers)
            .style(rule::default)
            .into()
    }

    fn pin_control(&self, panel_pin: PanelPin) -> Element<'static, PopupMessage> {
        let icon_size_px = self.config.theme.font.icon_size_px;
        match panel_pin.duration {
            PanelPinDuration::Permanent => anchor_marker(
                glyph_button(
                    Phosphor::PushPin(Weight::Fill),
                    icon_size_px,
                    text_color,
                    PopupMessage::ReleaseFromPanel(panel_pin.clone()),
                ),
                panel_pin,
            ),
            PanelPinDuration::ForcedByConfig { .. } => {
                IconGlyph::from(Phosphor::LockSimple(Weight::Fill)).view(icon_size_px, text_color)
            }
        }
    }
}
