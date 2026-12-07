use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    HardwareMenu, compute_group::ComputeMessage, gpu_group::GpuMessage,
    memory_board_group::MemoryBoardMessage, power_group::PowerMessage,
};
use crate::group_indicators::node_tree::{
    CascadeGroup, NodeAction, NodePlace, NodeStateMessage, PanelNode,
};

#[derive(Debug, Clone)]
pub enum HardwareMenuMessage {
    Compute(ComputeMessage),
    MemoryBoard(MemoryBoardMessage),
    Gpu(GpuMessage),
    Power(PowerMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for HardwareMenu {
    type Message = HardwareMenuMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, HardwareMenuMessage> {
        let child_place = match place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
                NodePlace::MenuHeader(layout)
            }
            NodePlace::PanelItem => NodePlace::PanelItem,
            NodePlace::Handle(_) => return Space::new().into(),
        };
        let children = [
            self.power_group
                .view(config, clock, child_place)
                .map(HardwareMenuMessage::Power),
            self.compute_group
                .view(config, clock, child_place)
                .map(HardwareMenuMessage::Compute),
            self.memory_board_group
                .view(config, clock, child_place)
                .map(HardwareMenuMessage::MemoryBoard),
            self.gpu_group
                .view(config, clock, child_place)
                .map(HardwareMenuMessage::Gpu),
        ];
        match child_place {
            NodePlace::PanelItem => Row::with_children(children).into(),
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) | NodePlace::Handle(_) => {
                Column::with_children(children).into()
            }
        }
    }
    fn update(
        &mut self,
        message: HardwareMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::Compute(message) => self
                .compute_group
                .update(message, config, clock)
                .map(HardwareMenuMessage::Compute),
            HardwareMenuMessage::MemoryBoard(message) => self
                .memory_board_group
                .update(message, config, clock)
                .map(HardwareMenuMessage::MemoryBoard),
            HardwareMenuMessage::Gpu(message) => self
                .gpu_group
                .update(message, config, clock)
                .map(HardwareMenuMessage::Gpu),
            HardwareMenuMessage::Power(message) => self
                .power_group
                .update(message, config, clock)
                .map(HardwareMenuMessage::Power),
            HardwareMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.compute_group
                    .update(ComputeMessage::State(shared.clone()), config, clock)
                    .map(HardwareMenuMessage::Compute),
                self.memory_board_group
                    .update(MemoryBoardMessage::State(shared.clone()), config, clock)
                    .map(HardwareMenuMessage::MemoryBoard),
                self.power_group
                    .update(PowerMessage::State(shared.clone()), config, clock)
                    .map(HardwareMenuMessage::Power),
                self.gpu_group
                    .update(GpuMessage::Shared(shared), config, clock)
                    .map(HardwareMenuMessage::Gpu),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<HardwareMenuMessage> {
        Subscription::batch([
            self.compute_group
                .subscription(config)
                .map(HardwareMenuMessage::Compute),
            self.memory_board_group
                .subscription(config)
                .map(HardwareMenuMessage::MemoryBoard),
            self.power_group
                .subscription(config)
                .map(HardwareMenuMessage::Power),
            self.gpu_group
                .subscription(config)
                .map(HardwareMenuMessage::Gpu),
        ])
    }
}

impl HardwareMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, HardwareMenuMessage>> {
        iter::once(
            CascadeGroup {
                identity: self.power_group.state.identity.clone(),
                header: self
                    .power_group
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.power_group.rows_view(config, clock, layout),
            }
            .map(HardwareMenuMessage::Power),
        )
        .chain(iter::once(
            CascadeGroup {
                identity: self.compute_group.state.identity.clone(),
                header: self
                    .compute_group
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.compute_group.rows_view(config, clock, layout),
            }
            .map(HardwareMenuMessage::Compute),
        ))
        .chain(iter::once(
            CascadeGroup {
                identity: self.memory_board_group.state.identity.clone(),
                header: self
                    .memory_board_group
                    .view(config, clock, NodePlace::MenuHeader(layout)),
                rows: self.memory_board_group.rows_view(config, clock, layout),
            }
            .map(HardwareMenuMessage::MemoryBoard),
        ))
        .chain(
            self.gpu_group
                .cascade_groups(config, clock, layout)
                .into_iter()
                .map(|group| group.map(HardwareMenuMessage::Gpu)),
        )
        .collect()
    }
}
