use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_keys::steam_library_indicators::SteamDownloadIndicatorKey,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::{panel_figures, panel_text},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    ContentActivityReading, OpenDownloads, SHOWN_WAITING_ENTRIES, SteamDownloadActivity,
    SteamDownloadsGroup, opens_downloads, waiting_entries,
};
const DOWNLOADING_LOOK: StatusLook = StatusLook {
    activity: Activity::On,
    severity: Severity::Normal,
};

pub struct DownloadRate {
    pub state: ChildState,
    pub sections: BTreeMap<DownloadRateSection, SectionNode<DownloadRate>>,
    pub press_states: PressStates<DownloadRate, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownloadRateSection {}

impl Default for DownloadRate {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: opens_downloads(),
        }
    }
}

impl Display for DownloadRate {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamDownloadIndicatorKey::Rate.fmt(formatter)
    }
}

impl Index<DownloadRateSection> for DownloadRate {
    type Output = SectionNode<DownloadRate>;

    fn index(&self, section: DownloadRateSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DownloadRate {
    type ChildKey = DownloadRateSection;
    type Child = SectionNode<DownloadRate>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent ContentActivityReading;
    type Message = OpenDownloads;

    fn child_keys(&self) -> impl Iterator<Item = DownloadRateSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<SteamDownloadsGroup> for DownloadRate {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &ContentActivityReading, _clock: Clock) -> Presence {
        match input.get().map(SteamDownloadActivity::from) {
            Some(SteamDownloadActivity::Downloading) => Presence::Listed,
            Some(SteamDownloadActivity::Quiet) | None => Presence::Unlisted,
        }
    }
    fn icon<'node>(
        &'node self,
        _input: &'node ContentActivityReading,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenDownloads> {
        status_glyph(
            Phosphor::DownloadSimple(Weight::Regular).into(),
            DOWNLOADING_LOOK,
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        input: &'node ContentActivityReading,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, OpenDownloads> {
        let Some(activity) = input.get() else {
            return ControlledValue::Absent;
        };
        ControlledValue::Uncontrolled(
            panel_figures(
                &config.theme.font,
                Quantity::transfer_rate(activity.download_rate)
                    .localized_text(config.calendar.locale),
            )
            .style(DOWNLOADING_LOOK.text_style())
            .into(),
        )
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

pub struct HiddenDownloads {
    pub state: ChildState,
    pub sections: BTreeMap<HiddenDownloadsSection, SectionNode<HiddenDownloads>>,
    pub press_states: PressStates<HiddenDownloads, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HiddenDownloadsSection {}

impl Default for HiddenDownloads {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::new(),
            press_states: opens_downloads(),
        }
    }
}

impl Display for HiddenDownloads {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        SteamDownloadIndicatorKey::HiddenEntries.fmt(formatter)
    }
}

impl Index<HiddenDownloadsSection> for HiddenDownloads {
    type Output = SectionNode<HiddenDownloads>;

    fn index(&self, section: HiddenDownloadsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for HiddenDownloads {
    type ChildKey = HiddenDownloadsSection;
    type Child = SectionNode<HiddenDownloads>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent ContentActivityReading;
    type Message = OpenDownloads;

    fn child_keys(&self) -> impl Iterator<Item = HiddenDownloadsSection> {
        self.sections.keys().copied()
    }
}

fn hidden_count(input: &ContentActivityReading) -> usize {
    input
        .get()
        .into_iter()
        .flat_map(waiting_entries)
        .skip(SHOWN_WAITING_ENTRIES)
        .count()
}

impl IndicatorNode<SteamDownloadsGroup> for HiddenDownloads {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: &ContentActivityReading, _clock: Clock) -> Presence {
        if hidden_count(input) == 0 {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }
    fn icon<'node>(
        &'node self,
        _input: &'node ContentActivityReading,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, OpenDownloads> {
        IconGlyph::from(Phosphor::DotsThree(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
    fn value<'node>(
        &'node self,
        input: &'node ContentActivityReading,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, OpenDownloads> {
        ControlledValue::Uncontrolled(
            panel_text(
                &config.theme.font,
                Quantity::count(hidden_count(input)).localized_text(config.calendar.locale),
            )
            .into(),
        )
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
