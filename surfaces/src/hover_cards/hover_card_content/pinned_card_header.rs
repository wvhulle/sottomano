use corredo::{popovers::anchor_marker, theming::text_color};
use iced::{
    Element, Length,
    alignment::Vertical,
    widget::{Column, container, row, rule},
};

use super::HoverCardContent;
use crate::{
    glyph_icons::{
        glyph_button::glyph_button,
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{CardHeader, PopupMessage},
    menu_handles::menu_pins::{GroupMenuPin, PanelPin, PanelPinDuration},
};

impl HoverCardContent<'_> {
    pub(super) fn card_header_rows(&self) -> Option<Element<'static, PopupMessage>> {
        let CardHeader::Pinned {
            group_title,
            pin: panel_pin,
        } = &self.hover_card.header
        else {
            return None;
        };
        let group_name = self.small_dim_text(group_title.to_string());
        let header: Element<'static, PopupMessage> = match &panel_pin.entry {
            GroupMenuPin::Group(_) => group_name.into(),
            GroupMenuPin::Item(indicator_key) => row([
                group_name.into(),
                self.small_dim_text("\u{203a}".to_owned()).into(),
                self.bold_title(&indicator_key.name).into(),
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center)
            .into(),
        };
        let pin_control = self.pin_control((**panel_pin).clone());
        let header_row: Element<'static, PopupMessage> = container(
            row([
                container(header)
                    .padding(self.title_padding())
                    .width(Length::Fill)
                    .into(),
                pin_control,
            ])
            .spacing(self.config.theme.spacing.item_gap)
            .align_y(Vertical::Center),
        )
        .padding(self.edge_row_padding())
        .into();
        Some(
            Column::with_children([header_row, self.separator_rule()])
                .spacing(self.config.theme.spacing.item_gap)
                .into(),
        )
    }

    fn separator_rule(&self) -> Element<'static, PopupMessage> {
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
