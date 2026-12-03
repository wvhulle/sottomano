use iced::Task;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::{
        indicator_state::{Activity, IndicatorState},
        shell_layer_appearance::ShellLayer,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{
            ExpansionChange, IndicatorGroupContent, IndicatorGroupExpansion,
            IndicatorGroupExpansionMessage, IndicatorListing,
        },
    },
    panel_menus::settings_menu::layer_appearance_controls::{
        AppearanceMessage, LayerAppearanceControls,
    },
};

#[derive(Debug, Clone)]
pub enum TooltipSettingsMessage {
    Expansion(IndicatorGroupExpansionMessage),
    Appearance(AppearanceMessage),
}

pub struct TooltipSettingsGroup {
    expansion: IndicatorGroupExpansion,
    pub layer: LayerAppearanceControls,
}

impl Default for TooltipSettingsGroup {
    fn default() -> Self {
        Self {
            expansion: IndicatorGroupExpansion::default(),
            layer: LayerAppearanceControls::new(ShellLayer::Tooltips),
        }
    }
}

impl TooltipSettingsGroup {
    pub fn load() -> Task<TooltipSettingsMessage> {
        LayerAppearanceControls::load(ShellLayer::Tooltips).map(TooltipSettingsMessage::Appearance)
    }

    pub fn collapse(&mut self) {
        if self.expansion.collapse() == ExpansionChange::JustCollapsed {
            self.layer.close();
        }
    }

    pub fn update(&mut self, message: TooltipSettingsMessage) -> Task<TooltipSettingsMessage> {
        match message {
            TooltipSettingsMessage::Expansion(expansion) => {
                if self.expansion.update(expansion) == ExpansionChange::JustCollapsed {
                    self.layer.close();
                }
                Task::none()
            }
            TooltipSettingsMessage::Appearance(appearance) => self
                .layer
                .update(appearance)
                .map(TooltipSettingsMessage::Appearance),
        }
    }

    pub fn group_content<'view>(
        &'view self,
        config: &'view Config,
    ) -> IndicatorGroupContent<'view> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::TooltipSettings,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::TooltipSettings.title(),
                Phosphor::ChatCenteredText(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            TooltipSettingsMessage::Expansion,
            IndicatorListing::Listed(
                self.layer
                    .indicators(config, TooltipSettingsMessage::Appearance)
                    .into_iter()
                    .collect(),
            ),
        )
    }
}
