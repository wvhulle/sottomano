use corredo::{
    changing_text::{MeasuredReadout, ReadoutLabels, steady_width_text},
    value_controls::ExpandingSliderParts,
};
use iced::{
    Alignment, Element, Length,
    alignment::Horizontal,
    widget::{Row, text::Wrapping},
};
use sottomano_surfaces::shell_theme::{
    status_look::StatusLook,
    themed_text::{panel_text, resolved_text_face, secondary_panel_text},
};
use sottomano_toml_config::Config;

use super::{
    ControlMessage, SliderCaption, SliderControl, SliderLabelFormat, SliderShownIndicator,
};
use crate::group_indicators::{
    indicator_drawing::{indicator_drawing, labeled_indicator},
    slider_control::slider_look::slider_look,
};

const CAPTION_WIDTH_IN_TEXT_SIZES: f32 = 7.0;

impl SliderControl {
    #[must_use]
    pub fn view<'view>(
        &'view self,
        config: &'view Config,
        shown_indicator: SliderShownIndicator,
    ) -> Element<'view, ControlMessage> {
        let SliderShownIndicator { face, readout } = shown_indicator;
        self.expanding_slider.view(
            ExpandingSliderParts {
                collapsed: Box::new(move || match self.label_format {
                    SliderLabelFormat::Labeled(_) => labeled_indicator(config, &face, &readout),
                    SliderLabelFormat::Unlabeled => indicator_drawing(config, &face, &readout),
                }),
                face: Box::new(move || self.state_glyph(config)),
                readout: Box::new(move || self.readout_view(config, Horizontal::Center)),
                look: Box::new(move || slider_look(config, self.severity(config))),
                decorate: Box::new(|content, _| content),
                gap_px: config.theme.spacing.item_gap,
                expansion_duration: config.theme.transition_duration,
            },
            ControlMessage::from,
        )
    }

    #[must_use]
    pub fn menu_view<'view>(&self, config: &Config) -> Element<'view, ControlMessage> {
        let open_row = self.expanding_slider.open_row(
            slider_look(config, self.severity(config)),
            self.readout_view(config, Horizontal::Right),
            config.theme.spacing.group_gap,
            ControlMessage::from,
        );
        match &self.caption {
            SliderCaption::Uncaptioned => open_row,
            SliderCaption::Captioned(caption_text) => Row::with_children([
                secondary_panel_text(&config.theme.font, caption_text.clone().into_owned())
                    .wrapping(Wrapping::None)
                    .width(Length::Fixed(
                        config.theme.font.text_size_px * CAPTION_WIDTH_IN_TEXT_SIZES,
                    ))
                    .into(),
                open_row,
            ])
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn state_glyph<'view>(&self, config: &Config) -> Element<'view, ControlMessage> {
        let state = self.shown_status_look(config);
        self.effective_icon()
            .with_weight(state.activity.weight())
            .view(config.theme.font.icon_size_px, state.glyph_color())
    }

    fn readout_view<'view>(
        &self,
        config: &Config,
        text_alignment: Horizontal,
    ) -> Element<'view, ControlMessage> {
        steady_width_text(
            MeasuredReadout::new(
                ReadoutLabels {
                    owner: self.name.clone(),
                    range: self.expanding_slider.range.clone(),
                    step: self.expanding_slider.slider_step,
                    format: self.readout,
                    context: config.calendar.locale,
                },
                resolved_text_face(&config.theme.font),
            ),
            panel_text(
                &config.theme.font,
                self.readout_text(config.calendar.locale),
            )
            .wrapping(Wrapping::None)
            .width(Length::Fill)
            .align_x(text_alignment)
            .style(StatusLook::default().text_style()),
        )
        .into()
    }
}
