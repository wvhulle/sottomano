use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::shell_layer_appearance::ShellLayer,
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{IndicatorGroupContent, IndicatorListing},
    },
    panel_menus::settings_menu::layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls,
    },
};

#[derive(Debug, Clone)]
pub enum TooltipSettingsMessage {
    Appearance(AppearanceMessage),
}

pub struct TooltipSettingsGroup {
    pub layer: LayerAppearanceControls,
}

impl Default for TooltipSettingsGroup {
    fn default() -> Self {
        Self {
            layer: LayerAppearanceControls::new(ShellLayer::Tooltips),
        }
    }
}

impl TooltipSettingsGroup {
    pub fn load() -> Task<TooltipSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Tooltips).map(TooltipSettingsMessage::Appearance)
    }

    pub fn group_collapsed(&mut self) {
        self.layer.close();
    }

    pub fn update(&mut self, message: TooltipSettingsMessage) -> Task<TooltipSettingsMessage> {
        match message {
            TooltipSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance)
                .map(TooltipSettingsMessage::Appearance),
        }
    }

    #[must_use]
    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
    ) -> IndicatorGroupContent<'view> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::TooltipSettings,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::TooltipSettings.title(),
                Phosphor::ChatCenteredText(Weight::Regular).into(),
            ),
            move || {
                IndicatorListing::Listed(
                    self.layer
                        .indicators(config, TooltipSettingsMessage::Appearance)
                        .into_iter()
                        .collect(),
                )
            },
        )
    }
}
