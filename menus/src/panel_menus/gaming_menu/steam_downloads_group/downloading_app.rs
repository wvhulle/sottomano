use bytesize::ByteSize;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::steam_client_files::steam_app_manifests::InstalledSteamApp;
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::opens_downloads;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::gaming_menu::steam_downloads_group::{
        SteamDownloadsInteraction, SteamDownloadsMessage,
    },
};

fn downloaded_share(installed_app: &InstalledSteamApp) -> Ratio {
    let downloaded = installed_app.bytes_downloaded as f64;
    let total = installed_app.bytes_to_download.max(1) as f64;
    Ratio::new::<ratio>((downloaded / total).clamp(0.0, 1.0))
}

pub struct DownloadingApp<'model> {
    pub installed_app: &'model InstalledSteamApp,
}

impl<'model> PanelNode<'model> for DownloadingApp<'model> {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.installed_app.name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::DownloadSimple(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<Section> {
        let installed_app = self.installed_app;
        let share = downloaded_share(installed_app);
        let locale = config.calendar.locale;
        vec![Section::new(
            "Downloading",
            dictionary_table([
                LabeledValue::new(
                    "Downloaded",
                    Quantity::size(ByteSize::b(installed_app.bytes_downloaded)),
                ),
                LabeledValue::new(
                    "To download",
                    Quantity::size(ByteSize::b(installed_app.bytes_to_download)),
                ),
                LabeledValue::new("Progress", Quantity::share(share).localized_text(locale)),
            ]),
        )]
    }
}

impl<'model> Indicator<'model> for DownloadingApp<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let share = downloaded_share(self.installed_app);
        let percent = (share.get::<ratio>() * 100.0).round();
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!("{percent}%")),
            gauge: ReadoutGauge::Gauged {
                fill: share,
                live: share,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, SteamDownloadsInteraction> {
        opens_downloads(gesture)
    }
}
