use iced::Task;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{shell_layer_appearance::ShellLayer, status_look::StatusLook},
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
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
}

#[derive(Clone, Copy)]
pub struct TooltipSettingsPanel<'model> {
    pub tooltip_settings: &'model TooltipSettingsGroup,
}

impl<'model> PanelNode<'model> for TooltipSettingsPanel<'model> {
    type Message = TooltipSettingsMessage;
    type Interaction = TooltipSettingsMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::TooltipSettings.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ChatCenteredText(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        self.tooltip_settings
            .layer
            .nodes(TooltipSettingsMessage::Appearance)
            .into_iter()
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for TooltipSettingsPanel<'model> {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::TooltipSettings)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::TooltipSettings.title()),
            status: StatusLook::default(),
        })
    }
}
