use std::borrow::Cow;

use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeGestures,
    NodeStateMessage, PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_key::NodeName,
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        themed_text::panel_text,
    },
};
use sottomano_system_commands::{
    container_power::{start_container, stop_container},
    sink_write_errors::GuestPowerError,
};
use sottomano_system_readings::container_run_state::RunChange;
use sottomano_toml_config::Config;

use super::{
    engine_containers::{EngineContainer, EngineRowRecord},
    row_power::{PowerHints, RowPower, power_change_task, power_switched},
};

pub struct EngineContainerRow {
    pub record: EngineRowRecord,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum EngineContainerMessage {
    Pressed,
    PowerRefused(GuestPowerError),
    State(NodeStateMessage),
}

const ENGINE_POWER_HINTS: PowerHints = PowerHints {
    stopping: "stop the container",
    starting: "start the container",
};

impl From<NodeStateMessage> for EngineContainerMessage {
    fn from(message: NodeStateMessage) -> Self {
        EngineContainerMessage::State(message)
    }
}

impl EngineContainerRow {
    fn glyph() -> IconGlyph {
        Phosphor::Package(Weight::Regular).into()
    }

    #[must_use]
    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, EngineContainerMessage> {
        status_glyph(
            Self::glyph(),
            self.record.look(),
            config.theme.font.icon_size_px,
        )
    }

    #[must_use]
    pub fn value_view<'node>(
        &self,
        config: &Config,
    ) -> ControlledValue<'node, EngineContainerMessage> {
        power_switched(
            config,
            panel_text(&config.theme.font, self.record.label()).into(),
            self.gestures(config, ()).power_glyph(),
        )
    }
}

impl PanelNode for EngineContainerRow {
    type Message = EngineContainerMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, EngineContainerMessage> {
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => self
                .gestures(config, ())
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(glyph_looks(
                            Self::glyph(),
                            self.record.look(),
                            config.theme.font.icon_size_px,
                        ))
                        .controlled_value(self.value_view(config))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(
                    self.value_view(config)
                        .joined(config.theme.spacing.item_gap),
                )
                .pressed_by(self.gestures(config, ()))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self
                .value_view(config)
                .joined(config.theme.spacing.item_gap),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, EngineContainerMessage> {
        self.record
            .power()
            .gestures(ENGINE_POWER_HINTS, EngineContainerMessage::Pressed)
    }

    fn update(
        &mut self,
        message: EngineContainerMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<EngineContainerMessage> {
        match message {
            EngineContainerMessage::Pressed => {
                let EngineRowRecord::Container {
                    engine_api,
                    socket_path,
                    container,
                    ..
                } = &self.record
                else {
                    return NodeAction::None;
                };
                let container_id = match container {
                    EngineContainer::Running(running) => running.id.clone(),
                    EngineContainer::Stopped(stopped) => stopped.id.clone(),
                    EngineContainer::Listed(listed) => listed.id.clone(),
                };
                let engine_api = *engine_api;
                let socket_path = socket_path.clone();
                let (RowPower::SwitchedOn(change) | RowPower::SwitchedOff(change)) =
                    self.record.power()
                else {
                    return NodeAction::None;
                };
                NodeAction::Run(power_change_task(
                    async move {
                        match change {
                            RunChange::Start => {
                                start_container(engine_api, &socket_path, &container_id).await
                            }
                            RunChange::Stop => {
                                stop_container(engine_api, &socket_path, &container_id).await
                            }
                        }
                    },
                    EngineContainerMessage::PowerRefused,
                ))
            }
            EngineContainerMessage::PowerRefused(refusal) => {
                tracing::warn!(error = %refusal, "container power change refused");
                NodeAction::None
            }
            EngineContainerMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for EngineContainerRow {
    fn name(&self) -> NodeName {
        NodeName::Named(Cow::Owned(self.record.name()))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card(self.record.sections(clock))
    }
}
