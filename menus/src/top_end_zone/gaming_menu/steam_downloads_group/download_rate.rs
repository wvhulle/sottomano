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
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::steam_client_files::steam_content_activity::SteamContentActivity;
use sottomano_toml_config::{Config, severity::Severity};

use super::{DownloadRowMessage, opens_downloads};
use crate::group_indicators::node_tree::{
    CardedNode, IndicatorState, NodeAction, NodeGestures, NodePlace, PanelItem, PanelNode,
    PlacedReading,
};

pub(super) const DOWNLOAD_RATE_NAME: &str = "Download rate";
pub(super) const HIDDEN_ENTRIES_NAME: &str = "More downloads";

const DOWNLOADING_LOOK: StatusLook = StatusLook {
    activity: Activity::On,
    severity: Severity::Good,
};

pub struct DownloadRateRow {
    pub state: IndicatorState,
}

impl DownloadRateRow {
    pub fn value_view<'node>(
        config: &Config,
        activity: &SteamContentActivity,
    ) -> Element<'node, DownloadRowMessage> {
        panel_text(
            &config.theme.font,
            Quantity::transfer_rate(activity.download_rate).localized_text(config.calendar.locale),
        )
        .style(DOWNLOADING_LOOK.text_style())
        .into()
    }
}

impl PanelNode for DownloadRateRow {
    type Message = DownloadRowMessage;
    type Input<'input> = PlacedReading<'input, SteamContentActivity>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, SteamContentActivity>,
    ) -> Element<'node, DownloadRowMessage> {
        fn icon_view<'node>(
            config: &Config,
            look: StatusLook,
        ) -> Element<'node, DownloadRowMessage> {
            status_glyph(
                IconGlyph::from(Phosphor::DownloadSimple(Weight::Regular)),
                look,
                config.theme.font.icon_size_px,
            )
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            icon_view(config, DOWNLOADING_LOOK.engaged_as(engagement))
                        })
                        .value(Self::value_view(config, input.reading))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, DOWNLOADING_LOOK))
                .value(Self::value_view(config, input.reading))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => Self::value_view(config, input.reading),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: PlacedReading<'node, SteamContentActivity>,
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

impl CardedNode for DownloadRateRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(DOWNLOAD_RATE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
    }
}

#[derive(Clone, Copy)]
pub struct HiddenEntriesInput {
    pub hidden_count: usize,
    pub place: NodePlace,
}

pub struct HiddenEntriesRow {
    pub state: IndicatorState,
}

impl HiddenEntriesRow {}

impl PanelNode for HiddenEntriesRow {
    type Message = DownloadRowMessage;
    type Input<'input> = HiddenEntriesInput;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: HiddenEntriesInput,
    ) -> Element<'node, DownloadRowMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, DownloadRowMessage> {
            IconGlyph::from(Phosphor::DotsThree(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(format!("{} more", input.hidden_count))
                        .icon(move |_engagement| icon_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem | NodePlace::Handle(_) => icon_view(config),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: HiddenEntriesInput,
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

impl CardedNode for HiddenEntriesRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(HIDDEN_ENTRIES_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::Input<'node>,
    ) -> HoverCard {
        self.gestures(config, input).hover_card(Vec::new())
    }
}
