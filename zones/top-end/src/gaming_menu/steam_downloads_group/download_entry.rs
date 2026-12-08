use bytesize::ByteSize;
use chrono::{Locale, TimeDelta};
use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeGestures, PanelItem,
        PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::steam_client_files::{
    steam_app_manifests::InstalledSteamApp,
    steam_content_activity::{QueuedUpdateHold, SteamContentActivity, SteamContentEntry},
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{DownloadRowMessage, opens_downloads};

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

pub(super) fn entry_section(entry: &SteamContentEntry, locale: Locale) -> SectionBody {
    let SteamContentEntry::Downloading(installed_app) = entry else {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("not downloading".into()),
        };
    };
    SectionBody::from(dictionary_table([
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
    ]))
}

pub struct DownloadEntryRow {
    pub app_name: String,
    pub state: IndicatorState,
}

#[derive(Clone, Copy)]
pub struct DownloadEntryFromParent<'parent> {
    pub entry: &'parent SteamContentEntry,
    pub activity: &'parent SubscribedSnapshot<SteamContentActivity>,
}

impl PanelNode for DownloadEntryRow {
    type Message = DownloadRowMessage;
    type FromParent<'parent> = DownloadEntryFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DownloadRowMessage> {
        fn value_view<'node>(
            config: &Config,
            clock: Clock,
            from_parent: DownloadEntryFromParent<'_>,
        ) -> Element<'node, DownloadRowMessage> {
            match from_parent.entry {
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
                | SteamContentEntry::Delayed { .. }) => panel_figures(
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

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent.entry))
                        .value(value_view(config, clock, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config, from_parent.entry))
                .value(value_view(config, clock, from_parent))
                .pressed_by(self.gestures(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, clock, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, DownloadRowMessage> {
        opens_downloads()
    }

    fn update(
        &mut self,
        message: DownloadRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DownloadRowMessage> {
        match message {
            DownloadRowMessage::State(message) => self.state.update(message, parent_state),
            DownloadRowMessage::OpenDownloads => NodeAction::None,
        }
    }
}

impl CardedNode for DownloadEntryRow {
    fn name(&self) -> NodeName {
        NodeName::Named(self.app_name.clone().into())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([from_parent
            .activity
            .section(|_| entry_section(from_parent.entry, config.calendar.locale))])
    }
}
