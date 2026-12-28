use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use bytesize::ByteSize;
use chrono::Locale;
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{ChildState, IndicatorNode, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::steam_game_indicators::SteamGameIndicatorKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use super::{RunningGameActivity, SteamGame, SteamGameIndicatorMessage};
pub(super) fn size_text(bytes: u64, locale: Locale) -> String {
    Quantity::size(ByteSize::b(bytes)).localized_text(locale)
}

pub struct InstallSize {
    pub state: ChildState,
    pub sections: BTreeMap<InstallSizeSection, SectionNode<InstallSize>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstallSizeSection {
    Installed,
}

impl Default for InstallSize {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                InstallSizeSection::Installed,
                SectionNode::<InstallSize>::listed(
                    "Installed",
                    |_node, activity, config, _clock| {
                        let locale = config.calendar.locale;
                        let installed_game = activity.installed_game;
                        let installed_app = installed_game.installed_app;
                        installed_game.library.titled_section("Installed", |_| {
                            SectionBody::from(dictionary_table([
                                LabeledValue::new(
                                    "Folder",
                                    installed_app.install_directory.display().to_string(),
                                ),
                                LabeledValue::new(
                                    "Share of library",
                                    Quantity::share(installed_game.library_share)
                                        .localized_text(locale),
                                ),
                                LabeledValue::new(
                                    "Free on its drive",
                                    size_text(installed_game.folder_usage.free_bytes, locale),
                                ),
                                LabeledValue::new(
                                    "App id",
                                    installed_app.app_id.number.to_string(),
                                ),
                            ]))
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for InstallSize {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamGameIndicatorKey::InstallSize.fmt(formatter)
    }
}

impl Index<InstallSizeSection> for InstallSize {
    type Output = SectionNode<InstallSize>;

    fn index(&self, section: InstallSizeSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for InstallSize {
    type ChildKey = InstallSizeSection;
    type Child = SectionNode<InstallSize>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = RunningGameActivity<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = InstallSizeSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamGame> for InstallSize {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, SteamGameIndicatorMessage> {
        IconGlyph::from(Phosphor::HardDrives(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: RunningGameActivity<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, SteamGameIndicatorMessage> {
        let share = input.installed_game.library_share;
        ControlledValue::Uncontrolled(
            Gauge::new(
                share,
                StatusLook::default(),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .live(share)
            .into(),
        )
    }
}
