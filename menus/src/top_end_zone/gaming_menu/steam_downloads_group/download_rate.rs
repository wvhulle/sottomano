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
    IndicatorState, NodeAction, NodeGestures, NodePlace, PanelItem, PanelNode,
};

pub(super) const DOWNLOAD_RATE_NAME: &str = "Download rate";
pub(super) const HIDDEN_ENTRIES_NAME: &str = "More downloads";

const DOWNLOADING_LOOK: StatusLook = StatusLook {
    activity: Activity::On,
    severity: Severity::Good,
};

#[derive(Clone, Copy)]
pub struct DownloadRateInput<'input> {
    pub activity: &'input SteamContentActivity,
    pub place: NodePlace,
}

pub struct DownloadRateRow {
    pub state: IndicatorState,
}

impl DownloadRateRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(DOWNLOAD_RATE_NAME)
    }

    pub fn icon_view<'node>(
        &self,
        config: &Config,
        look: StatusLook,
    ) -> Element<'node, DownloadRowMessage> {
        status_glyph(
            IconGlyph::from(Phosphor::DownloadSimple(Weight::Regular)),
            look,
            config.theme.font.icon_size_px,
        )
    }

    pub fn value_view<'node>(
        &self,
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
    type Input<'input> = DownloadRateInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: DownloadRateInput<'node>,
    ) -> Element<'node, DownloadRowMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            self.icon_view(config, DOWNLOADING_LOOK.engaged_as(engagement))
                        })
                        .value(self.value_view(config, input.activity))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, DOWNLOADING_LOOK))
                .value(self.value_view(config, input.activity))
                .pressed_by(self.gestures(config, input))
                .view(&self.state, config),
            NodePlace::Handle(_) => self.value_view(config, input.activity),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: DownloadRateInput<'node>,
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
            DownloadRowMessage::State(message) => self.state.update(message).into(),
            DownloadRowMessage::OpenDownloads => NodeAction::None,
        }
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

impl HiddenEntriesRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(HIDDEN_ENTRIES_NAME)
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, DownloadRowMessage> {
        IconGlyph::from(Phosphor::DotsThree(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
}

impl PanelNode for HiddenEntriesRow {
    type Message = DownloadRowMessage;
    type Input<'input> = HiddenEntriesInput;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: HiddenEntriesInput,
    ) -> Element<'node, DownloadRowMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(format!("{} more", input.hidden_count))
                        .icon(move |_engagement| self.icon_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem | NodePlace::Handle(_) => self.icon_view(config),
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
            DownloadRowMessage::State(message) => self.state.update(message).into(),
            DownloadRowMessage::OpenDownloads => NodeAction::None,
        }
    }
}
