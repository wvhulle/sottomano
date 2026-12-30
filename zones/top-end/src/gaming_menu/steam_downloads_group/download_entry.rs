use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use bytesize::ByteSize;
use chrono::{Locale, TimeDelta};
use corredo::{popovers::ControlledValue, press_actions::PressAction, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildState, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::steam_library_indicators::SteamAppKey,
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    steam_client_files::{
        steam_app_manifests::InstalledSteamApp,
        steam_content_activity::{QueuedUpdateHold, SteamContentActivitySource, SteamContentEntry},
    },
};
use sottomano_toml_config::Config;
use uom::si::{f64::Ratio, ratio::ratio};

use super::{
    ContentActivityReading, OpenDownloads, SHOWN_WAITING_ENTRIES, SteamDownloadsGroup,
    opens_downloads, waiting_entries,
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

pub struct DownloadEntry {
    pub state: ChildState,
    pub app: SteamAppKey,
    pub sections: BTreeMap<DownloadEntrySection, SectionNode<DownloadEntry>>,
    pub press_states: PressStates<DownloadEntry, ()>,
}

impl DownloadEntry {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Queue(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<DownloadEntrySection, SectionNode<DownloadEntry>> {
        BTreeMap::from([(
            DownloadEntrySection::Progress,
            SectionNode::<DownloadEntry>::listed(
                SteamContentActivitySource::NAME,
                |node, input, config, _clock| {
                    input.section(|_| match node.content_entry(input) {
                        Some(entry) => entry_section(entry, config.calendar.locale),
                        None => SectionBody::from(dictionary_table([])),
                    })
                },
            ),
        )])
    }

    pub(crate) fn listed_presses() -> PressStates<DownloadEntry, ()> {
        opens_downloads()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownloadEntrySection {
    Progress,
}

impl From<SteamAppKey> for DownloadEntry {
    fn from(app: SteamAppKey) -> Self {
        Self {
            state: ChildState::default(),
            app,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl DownloadEntry {
    fn content_entry<'reading>(
        &self,
        input: &'reading ContentActivityReading,
    ) -> Option<&'reading SteamContentEntry> {
        input
            .get()?
            .entries
            .iter()
            .find(|entry| entry_app(entry).app_id == self.app.app_id)
    }
}

impl Display for DownloadEntry {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.app.fmt(formatter)
    }
}

impl Index<DownloadEntrySection> for DownloadEntry {
    type Output = SectionNode<DownloadEntry>;

    fn index(&self, section: DownloadEntrySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DownloadEntry {
    type ChildKey = DownloadEntrySection;
    type Child = SectionNode<DownloadEntry>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent ContentActivityReading;
    type Message = OpenDownloads;

    fn child_keys(&self) -> impl Iterator<Item = DownloadEntrySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamDownloadsGroup> for DownloadEntry {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &ContentActivityReading, _clock: Clock) -> Presence {
        match self.content_entry(input) {
            Some(SteamContentEntry::Downloading(_)) => Presence::Listed,
            Some(waiting_entry) => {
                let shown = input
                    .get()
                    .into_iter()
                    .flat_map(waiting_entries)
                    .take(SHOWN_WAITING_ENTRIES)
                    .any(|entry| entry_app(entry).app_id == entry_app(waiting_entry).app_id);
                if shown {
                    Presence::Listed
                } else {
                    Presence::Unlisted
                }
            }
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: &'node ContentActivityReading,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenDownloads> {
        match self.content_entry(input) {
            Some(SteamContentEntry::Queued {
                hold: QueuedUpdateHold::Suspended,
                ..
            }) => Phosphor::Pause(Weight::Regular).into(),
            Some(SteamContentEntry::Delayed { .. }) => {
                Phosphor::ClockCountdown(Weight::Regular).into()
            }
            Some(SteamContentEntry::Downloading(_)) => {
                Phosphor::DownloadSimple(Weight::Regular).into()
            }
            Some(SteamContentEntry::Queued {
                hold: QueuedUpdateHold::Waiting,
                ..
            })
            | None => self.node_glyph(),
        }
        .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: &'node ContentActivityReading,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, OpenDownloads> {
        match self.content_entry(input) {
            Some(SteamContentEntry::Downloading(installed_app)) => {
                let share = downloaded_share(installed_app);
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
            Some(waiting_entry) => ControlledValue::Uncontrolled(
                panel_figures(
                    &config.theme.font,
                    waiting_label(waiting_entry, clock, config.calendar.locale),
                )
                .into(),
            ),
            None => ControlledValue::Absent,
        }
    }

    fn gestures<'node>(
        &'node self,
        input: &'node ContentActivityReading,
        config: &'node Config,
    ) -> NodeGestures<'node, OpenDownloads> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
