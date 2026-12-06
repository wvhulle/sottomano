use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::steam_client_files::steam_content_activity::SteamContentActivity;
use sottomano_toml_config::{Config, severity::Severity};

use super::opens_downloads;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::gaming_menu::steam_downloads_group::{
        SteamDownloadsInteraction, SteamDownloadsMessage,
    },
};
pub struct DownloadRate<'model> {
    pub activity: &'model SteamContentActivity,
}

impl<'model> PanelNode<'model> for DownloadRate<'model> {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Download rate")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::DownloadSimple(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook {
            severity: Severity::Good,
            ..StatusLook::default()
        }
    }
}

impl<'model> Indicator<'model> for DownloadRate<'model> {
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
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::transfer_rate(self.activity.download_rate)
                    .localized_text(config.calendar.locale),
            ),
            ..IndicatorReadout::default()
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

pub struct DownloadQueue;

impl PanelNode<'_> for DownloadQueue {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Download queue")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Queue(Weight::Regular).into())
    }
}

impl<'model> Indicator<'model> for DownloadQueue {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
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
