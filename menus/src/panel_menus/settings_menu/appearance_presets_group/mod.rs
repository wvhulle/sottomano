use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::{
        indicator_state::{Activity, IndicatorState},
        shell_layer_appearance::LookComparison,
    },
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorValue},
        indicator_drawing::IndicatorIcon,
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
            IndicatorListing,
        },
    },
    panel_menus::settings_menu::appearance_presets::{AppearancePreset, ShellAppearance},
};

#[derive(Debug, Clone)]
pub enum AppearancePresetsMessage {
    Apply(AppearancePreset),
    Expansion(IndicatorGroupExpansionMessage),
}

fn preset_group_indicator<'view>(
    preset: AppearancePreset,
    current: &ShellAppearance,
) -> GroupIndicator<'view> {
    let display_state = match preset.applied_to(*current).look_comparison(current) {
        LookComparison::Matching => IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
        LookComparison::Differing => IndicatorState {
            activity: Activity::Off,
            severity: Severity::Normal,
        },
    };
    GroupIndicator::composed(
        preset.name(),
        IndicatorIcon::IconGlyph {
            glyph: preset.icon().into(),
            state: display_state,
        },
        IndicatorValue::Nothing,
        Box::new(|_| Vec::new()),
    )
    .with_hover_card(Box::new(move |_| {
        vec![Section::new(
            "Description",
            SectionWidget::paragraph(preset.description()),
        )]
    }))
    .on_press(preset.press_does(), AppearancePresetsMessage::Apply(preset))
}

#[derive(Default)]
pub struct AppearancePresetsGroup {
    expansion: IndicatorGroupExpansion,
}

impl AppearancePresetsGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

    pub fn update_expansion(&mut self, message: IndicatorGroupExpansionMessage) {
        self.expansion.update(message);
    }

    pub fn group_content<'view>(
        &'view self,
        current: &ShellAppearance,
    ) -> IndicatorGroupContent<'view> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::AppearancePresets,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::AppearancePresets.title(),
                Phosphor::Palette(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            AppearancePresetsMessage::Expansion,
            IndicatorListing::Listed(
                AppearancePreset::ALL
                    .into_iter()
                    .map(|preset| preset_group_indicator(preset, current))
                    .collect(),
            ),
        )
    }
}
