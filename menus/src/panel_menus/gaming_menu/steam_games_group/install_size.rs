use bytesize::ByteSize;
use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_toml_config::Config;

use super::{InstalledGame, SteamGamesInteraction, SteamGamesMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode},
};

pub(super) fn size_text(bytes: u64, locale: Locale) -> String {
    Quantity::size(ByteSize::b(bytes)).localized_text(locale)
}

pub struct InstallSize<'model> {
    pub installed_game: InstalledGame<'model>,
}

impl<'model> PanelNode<'model> for InstallSize<'model> {
    type Message = SteamGamesMessage;
    type Interaction = SteamGamesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Install size")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HardDrives(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<Section> {
        let locale = config.calendar.locale;
        let installed_app = self.installed_game.installed_app;
        vec![Section::new(
            "Installed",
            dictionary_table([
                LabeledValue::new(
                    "Folder",
                    installed_app.install_directory.display().to_string(),
                ),
                LabeledValue::new(
                    "Share of library",
                    Quantity::share(self.installed_game.library_share).localized_text(locale),
                ),
                LabeledValue::new(
                    "Free on its drive",
                    size_text(self.installed_game.folder_usage.free_bytes, locale),
                ),
                LabeledValue::new("App id", installed_app.app_id.number.to_string()),
            ]),
        )]
    }
}

impl<'model> Indicator<'model> for InstallSize<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let share = self.installed_game.library_share;
        IndicatorReadout {
            label: ReadoutLabel::Labeled(size_text(
                self.installed_game.installed_app.size_on_disk_bytes,
                config.calendar.locale,
            )),
            gauge: ReadoutGauge::Gauged {
                fill: share,
                live: share,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }
}
