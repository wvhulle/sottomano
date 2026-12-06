use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionWidget},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        shell_layer_appearance::LookComparison,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::Config;

use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_controls::IndicatorPinning,
        indicator_drawing::NodeIcon,
        panel_node::{
            ErasedIndicator, ErasedNode, Held, Indicator, IndicatorGroup, PanelNode, Press,
        },
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        settings_menu::appearance_presets::{AppearancePreset, ShellAppearance},
    },
};

#[derive(Debug, Clone)]
pub enum AppearancePresetsMessage {
    Apply(AppearancePreset),
}

#[derive(Default)]
pub struct AppearancePresetsGroup {}

pub struct AppearancePresetRow {
    pub preset: AppearancePreset,
    pub current: ShellAppearance,
}

impl<'model> PanelNode<'model> for AppearancePresetRow {
    type Message = PanelMenusMessage;
    type Interaction = AppearancePresetsMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(self.preset.name())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(self.preset.icon().into())
    }

    fn status(&self) -> StatusLook {
        match self
            .preset
            .applied_to(self.current)
            .look_comparison(&self.current)
        {
            LookComparison::Matching => StatusLook::default(),
            LookComparison::Differing => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        vec![Section::new(
            "Description",
            SectionWidget::paragraph(self.preset.description()),
        )]
    }
}

impl<'model> Indicator<'model> for AppearancePresetRow {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pinning(&self, _config: &Config) -> IndicatorPinning {
        IndicatorPinning::Unpinnable
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, AppearancePresetsMessage> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: self.preset.press_does(),
                interaction: AppearancePresetsMessage::Apply(self.preset),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct AppearancePresetsPanel {
    pub current: ShellAppearance,
}

impl<'model> PanelNode<'model> for AppearancePresetsPanel {
    type Message = PanelMenusMessage;
    type Interaction = AppearancePresetsMessage;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::AppearancePresets.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Palette(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        AppearancePreset::ALL
            .into_iter()
            .map(|preset| {
                ErasedIndicator(AppearancePresetRow {
                    preset,
                    current: self.current,
                })
                .into()
            })
            .collect()
    }
}

impl IndicatorGroup<'_> for AppearancePresetsPanel {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::AppearancePresets)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::AppearancePresets.title()),
            status: StatusLook::default(),
        })
    }
}
