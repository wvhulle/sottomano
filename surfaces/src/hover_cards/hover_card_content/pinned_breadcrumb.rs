use corredo::{
    popovers::anchor_marker,
    theming::{FrameStyle, text_color},
};
use iced::{
    Element, Length, Padding,
    alignment::Vertical,
    border::Radius,
    widget::{container, row},
};

use super::{HoverCardContent, attached_panel::recessed_block};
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
        frame: FrameStyle,
        corners: Radius,
    ) -> Element<'static, PopupMessage> {
        let spacing = &self.config.theme.spacing;
        let group_name = self.small_dim_text(breadcrumb.group_title.to_string());
        let pinned_entry = match &breadcrumb.pin.entry {
            GroupMenuPin::Group(_) => self.small_dim_text("whole group".to_owned()),
            GroupMenuPin::Item(indicator_key) => self.small_text(indicator_key.child.to_string()),
        };
        let trail: Element<'static, PopupMessage> = row([
            group_name.into(),
            self.small_dim_text("\u{203a}".to_owned()).into(),
            pinned_entry.into(),
        ])
        .spacing(spacing.item_gap)
        .align_y(Vertical::Center)
        .into();
        let padded_strip = container(
            row([
                container(trail)
                    .padding(self.title_padding())
                    .width(Length::Fill)
                    .into(),
                self.pin_control((*breadcrumb.pin).clone()),
            ])
            .spacing(spacing.item_gap)
            .align_y(Vertical::Center),
        )
        .padding(
            Padding::ZERO
                .vertical(spacing.item_gap)
                .horizontal(spacing.surface_inset),
        );
        recessed_block(padded_strip.into(), frame, corners)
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
