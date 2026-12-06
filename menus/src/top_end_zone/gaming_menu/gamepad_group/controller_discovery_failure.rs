use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Section, SectionWidget},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::delivery_cadence_drivers::ChangeWatchFailure;
use sottomano_toml_config::{Config, severity::Severity};

use crate::group_indicators::{
    indicator_drawing::failure_marker,
    node_tree::{
        GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        PinState,
    },
};

pub(super) const CONTROLLER_DISCOVERY_GROUP: &str = "controller_discovery";
const CONTROLLER_DISCOVERY_NAME: &str = "Controller discovery";

const FAILED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

#[derive(Debug, Default)]
pub(super) enum ControllerDiscovery {
    #[default]
    Watching,
    Failed(ChangeWatchFailure),
}

#[derive(Clone, Copy)]
pub struct DiscoveryInput<'input> {
    pub failure: &'input ChangeWatchFailure,
    pub place: NodePlace,
}

pub struct DiscoveryFailureRow {
    pub state: IndicatorState,
}

impl DiscoveryFailureRow {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(CONTROLLER_DISCOVERY_NAME)
    }

    pub fn sections(&self, failure: &ChangeWatchFailure) -> Vec<Section> {
        vec![
            Section::new("Error", SectionWidget::paragraph(failure.to_string())),
            Section::new(
                "Hotplug",
                SectionWidget::paragraph(
                    "New or removed controllers are not noticed until the panel restarts.",
                ),
            ),
        ]
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        look: StatusLook,
    ) -> Element<'node, NodeStateMessage> {
        status_glyph(
            IconGlyph::from(Phosphor::GameController(Weight::Regular)),
            look,
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for DiscoveryFailureRow {
    type Message = NodeStateMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        place: NodePlace,
    ) -> Element<'node, NodeStateMessage> {
        match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |engagement| {
                        self.icon_view(config, FAILED_LOOK.engaged_as(engagement))
                    })
                    .value(failure_marker(config, FAILED_LOOK))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(self.icon_view(config, FAILED_LOOK))
                .value(failure_marker(config, FAILED_LOOK))
                .view(&self.state, config),
            NodePlace::Handle(_) => failure_marker(config, FAILED_LOOK),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message).into()
    }
}

pub struct DiscoveryGroup {
    pub failure_row: DiscoveryFailureRow,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum DiscoveryMessage {
    FailureRow(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DiscoveryMessage {
    fn from(message: NodeStateMessage) -> Self {
        DiscoveryMessage::State(message)
    }
}

impl Default for DiscoveryGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::Gamepad,
            CONTROLLER_DISCOVERY_GROUP,
        ));
        Self {
            failure_row: DiscoveryFailureRow {
                state: IndicatorState::from(
                    state.row_key(NodeName::fixed(CONTROLLER_DISCOVERY_NAME)),
                ),
            },
            state,
        }
    }
}

impl DiscoveryGroup {
    pub fn name(&self) -> NodeName {
        NodeName::fixed(CONTROLLER_DISCOVERY_NAME)
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, DiscoveryMessage> {
        IconGlyph::from(Phosphor::Joystick(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }
}

impl DiscoveryGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DiscoveryMessage>> {
        vec![
            self.failure_row.state.menu_item(
                self.failure_row
                    .view(config, clock, NodePlace::MenuRow(layout))
                    .map(DiscoveryMessage::FailureRow),
            ),
        ]
    }
}

impl PanelNode for DiscoveryGroup {
    type Message = DiscoveryMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, DiscoveryMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(failure_marker(config, FAILED_LOOK))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let headline = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(self.icon_view(config))
                        .value(failure_marker(config, FAILED_LOOK))
                        .group_view(&self.state, config)
                });
                let failure_row = (self.failure_row.state.effective_pin() == PinState::Pinned)
                    .then(|| {
                        self.failure_row
                            .view(config, clock, place)
                            .map(DiscoveryMessage::FailureRow)
                    });
                Row::with_children(headline.into_iter().chain(failure_row))
                    .align_y(Alignment::Center)
                    .into()
            }
            NodePlace::Handle(_) => {
                row![self.icon_view(config), failure_marker(config, FAILED_LOOK)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    }

    fn update(
        &mut self,
        message: DiscoveryMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DiscoveryMessage> {
        match message {
            DiscoveryMessage::FailureRow(message) => self
                .failure_row
                .update(message, config, clock)
                .map(DiscoveryMessage::FailureRow),
            DiscoveryMessage::State(message @ NodeStateMessage::Restore(_)) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored.into(),
                    self.failure_row
                        .update(message, config, clock)
                        .map(DiscoveryMessage::FailureRow),
                ])
            }
            DiscoveryMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![
                    changed.into(),
                    self.failure_row
                        .update(inherit, config, clock)
                        .map(DiscoveryMessage::FailureRow),
                ])
            }
        }
    }
}
