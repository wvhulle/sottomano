use bytesize::ByteSize;
use chrono::{Locale, TimeDelta};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp,
    steam_content_activity::{QueuedUpdateHold, SteamContentEntry},
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{DownloadRowMessage, opens_downloads};
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        IndicatorState, NodeAction, NodeGestures, NodePlace, PanelItem, PanelNode, PlacedReading,
    },
};

fn downloaded_share(installed_app: &InstalledSteamApp) -> Ratio {
    let downloaded = installed_app.bytes_downloaded as f64;
    let total = installed_app.bytes_to_download.max(1) as f64;
    Ratio::new::<ratio>((downloaded / total).clamp(0.0, 1.0))
}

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

pub(super) fn entry_app(entry: &SteamContentEntry) -> &InstalledSteamApp {
    match entry {
        SteamContentEntry::Queued { installed_app, .. }
        | SteamContentEntry::Delayed { installed_app, .. }
        | SteamContentEntry::Downloading(installed_app) => installed_app,
    }
}

pub(super) fn entry_sections(entry: &SteamContentEntry, locale: Locale) -> Vec<Section> {
    let SteamContentEntry::Downloading(installed_app) = entry else {
        return Vec::new();
    };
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
            LabeledValue::new(
                "Progress",
                Quantity::share(downloaded_share(installed_app)).localized_text(locale),
            ),
        ]),
    )]
}

pub struct DownloadEntryRow {
    pub app_name: String,
    pub state: IndicatorState,
}

impl DownloadEntryRow {
    pub fn name(&self) -> NodeName {
        NodeName::Named(self.app_name.clone().into())
    }
}

impl PanelNode for DownloadEntryRow {
    type Message = DownloadRowMessage;
    type Input<'input> = PlacedReading<'input, SteamContentEntry>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, SteamContentEntry>,
    ) -> Element<'node, DownloadRowMessage> {
        fn value_view<'node>(
            config: &Config,
            clock: Clock,
            input: PlacedReading<'_, SteamContentEntry>,
        ) -> Element<'node, DownloadRowMessage> {
            match input.reading {
                SteamContentEntry::Downloading(installed_app) => {
                    let share = downloaded_share(installed_app);
                    Gauge::new(
                        share,
                        StatusLook::default(),
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .live(share)
                    .into()
                }
                waiting_entry @ (SteamContentEntry::Queued { .. }
                | SteamContentEntry::Delayed { .. }) => panel_text(
                    &config.theme.font,
                    waiting_label(waiting_entry, clock, config.calendar.locale),
                )
                .into(),
            }
        }

        fn icon_view<'node>(
            config: &Config,
            entry: &SteamContentEntry,
        ) -> Element<'node, DownloadRowMessage> {
            IconGlyph::from(match entry {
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
            })
            .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.reading))
                        .value(value_view(config, clock, input))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, clock, input))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, clock, input),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: PlacedReading<'node, SteamContentEntry>,
    ) -> NodeGestures<'node, DownloadRowMessage> {
        opens_downloads()
    }

    fn update(
        &mut self,
        message: DownloadRowMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<DownloadRowMessage> {
        match message {
            DownloadRowMessage::State(message) => self.state.update(message),
            DownloadRowMessage::OpenDownloads => NodeAction::None,
        }
    }
}
