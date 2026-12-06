use chrono::{Locale, TimeDelta};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
    localized_text::localized_durations::duration_text,
};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp,
    steam_content_activity::{QueuedUpdateHold, SteamContentEntry},
};
use sottomano_toml_config::Config;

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

fn waiting_label(entry: &SteamContentEntry, clock: Clock, locale: Locale) -> String {
    match entry {
        SteamContentEntry::Queued {
            hold: QueuedUpdateHold::Waiting,
            ..
        } => "queued".to_owned(),
        SteamContentEntry::Queued {
            hold: QueuedUpdateHold::Suspended,
            ..
        } => "paused".to_owned(),
        SteamContentEntry::Delayed { update_due_at, .. } => {
            let remaining: TimeDelta = *update_due_at - clock.local().naive_local();
            if remaining > TimeDelta::zero() {
                format!("update in {}", duration_text(remaining, locale))
            } else {
                "update due".to_owned()
            }
        }
        SteamContentEntry::Downloading(_) => "downloading".to_owned(),
    }
}

fn waiting_app(entry: &SteamContentEntry) -> &InstalledSteamApp {
    match entry {
        SteamContentEntry::Queued { installed_app, .. }
        | SteamContentEntry::Delayed { installed_app, .. }
        | SteamContentEntry::Downloading(installed_app) => installed_app,
    }
}

pub struct WaitingApp<'model> {
    pub entry: &'model SteamContentEntry,
}

impl<'model> PanelNode<'model> for WaitingApp<'model> {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(waiting_app(self.entry).name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.entry {
                SteamContentEntry::Queued {
                    hold: QueuedUpdateHold::Waiting,
                    ..
                } => Phosphor::Queue(Weight::Regular),
                SteamContentEntry::Queued {
                    hold: QueuedUpdateHold::Suspended,
                    ..
                } => Phosphor::Pause(Weight::Regular),
                SteamContentEntry::Delayed { .. } => Phosphor::ClockCountdown(Weight::Regular),
                SteamContentEntry::Downloading(_) => Phosphor::DownloadSimple(Weight::Regular),
            }
            .into(),
        )
    }
}

impl<'model> Indicator<'model> for WaitingApp<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(waiting_label(self.entry, clock, config.calendar.locale)),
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

pub struct HiddenEntries {
    pub hidden_count: usize,
}

impl PanelNode<'_> for HiddenEntries {
    type Message = SteamDownloadsMessage;
    type Interaction = SteamDownloadsInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(format!("{} more", self.hidden_count).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::DotsThree(Weight::Regular).into())
    }
}

impl<'model> Indicator<'model> for HiddenEntries {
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
