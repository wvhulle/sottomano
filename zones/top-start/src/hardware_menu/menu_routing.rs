use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::udev_hardware_identity::{HostHardware, HostHardwareSource},
};
use sottomano_toml_config::Config;

use super::{
    HardwareMenu, compute_group::ComputeMessage, gpu_group::GpuMessage,
    memory_board_group::MemoryBoardMessage, power_group::PowerMessage,
};

#[derive(Debug, Clone)]
pub enum HardwareMenuMessage {
    HostHardware(Box<Result<HostHardware, <HostHardwareSource as Source>::SourceError>>),
    Compute(ComputeMessage),
    MemoryBoard(MemoryBoardMessage),
    Gpu(GpuMessage),
    Power(PowerMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for HardwareMenu {
    type Message = HardwareMenuMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, HardwareMenuMessage> {
        let child_place = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                DrawPlacement::GroupRow(layout)
            }
            DrawPlacement::PanelItem => DrawPlacement::PanelItem,
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        let children = [
            self.power_group
                .view(config, clock, child_place, (), ())
                .map(HardwareMenuMessage::Power),
            self.compute_group
                .view(config, clock, child_place, (), &self.host_hardware)
                .map(HardwareMenuMessage::Compute),
            self.memory_board_group
                .view(config, clock, child_place, (), &self.host_hardware)
                .map(HardwareMenuMessage::MemoryBoard),
            self.gpu_group
                .view(config, clock, child_place, (), ())
                .map(HardwareMenuMessage::Gpu),
        ];
        match child_place {
            DrawPlacement::PanelItem => Row::with_children(children).into(),
            DrawPlacement::IndicatorRow(_)
            | DrawPlacement::GroupRow(_)
            | DrawPlacement::Handle(_) => Column::with_children(children).into(),
        }
    }
    fn update(
        &mut self,
        message: HardwareMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<HardwareMenuMessage> {
        match message {
            HardwareMenuMessage::HostHardware(delivery) => {
                self.host_hardware.receive(*delivery, clock);
                self.memory_board_group
                    .update(
                        MemoryBoardMessage::HardwareRenewed,
                        config,
                        clock,
                        &self.host_hardware,
                    )
                    .map(HardwareMenuMessage::MemoryBoard)
            }
            HardwareMenuMessage::Compute(message) => self
                .compute_group
                .update(message, config, clock, &self.host_hardware)
                .map(HardwareMenuMessage::Compute),
            HardwareMenuMessage::MemoryBoard(message) => self
                .memory_board_group
                .update(message, config, clock, &self.host_hardware)
                .map(HardwareMenuMessage::MemoryBoard),
            HardwareMenuMessage::Gpu(message) => self
                .gpu_group
                .update(message, config, clock, ())
                .map(HardwareMenuMessage::Gpu),
            HardwareMenuMessage::Power(message) => self
                .power_group
                .update(message, config, clock, ())
                .map(HardwareMenuMessage::Power),
            HardwareMenuMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);
                NodeAction::Batch(vec![
                    self.compute_group
                        .update(
                            ComputeMessage::State(shared.clone()),
                            config,
                            clock,
                            &self.host_hardware,
                        )
                        .map(HardwareMenuMessage::Compute),
                    self.memory_board_group
                        .update(
                            MemoryBoardMessage::State(shared.clone()),
                            config,
                            clock,
                            &self.host_hardware,
                        )
                        .map(HardwareMenuMessage::MemoryBoard),
                    self.power_group
                        .update(PowerMessage::State(shared.clone()), config, clock, ())
                        .map(HardwareMenuMessage::Power),
                    self.gpu_group
                        .update(GpuMessage::Shared(shared), config, clock, ())
                        .map(HardwareMenuMessage::Gpu),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<HardwareMenuMessage> {
        let host_hardware_live = iter::once(
            self.compute_group
                .cpu_identity
                .state
                .liveness(&self.compute_group.state),
        )
        .chain(self.memory_board_group.hardware_readers())
        .any(|liveness| liveness != Liveness::Closed);
        let host_hardware = if host_hardware_live {
            self.system_bus
                .subscription(|system_bus| source_subscription(HostHardwareSource { system_bus }))
                .map(|delivery| HardwareMenuMessage::HostHardware(Box::new(delivery)))
        } else {
            Subscription::none()
        };
        Subscription::batch([
            host_hardware,
            self.compute_group
                .subscription(config, &self.host_hardware)
                .map(HardwareMenuMessage::Compute),
            self.memory_board_group
                .subscription(config, &self.host_hardware)
                .map(HardwareMenuMessage::MemoryBoard),
            self.power_group
                .subscription(config, ())
                .map(HardwareMenuMessage::Power),
            self.gpu_group
                .subscription(config, ())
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
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HardwareMenuMessage>> {
        iter::once(
            CascadeGroup::with_rows_when_open(
                self.power_group.state.key.clone(),
                self.power_group
                    .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                open_submenus,
                || self.power_group.rows_view(config, clock, layout),
            )
            .map(HardwareMenuMessage::Power),
        )
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.compute_group.state.key.clone(),
                self.compute_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    &self.host_hardware,
                ),
                open_submenus,
                || {
                    self.compute_group
                        .rows_view(&self.host_hardware, config, clock, layout)
                },
            )
            .map(HardwareMenuMessage::Compute),
        ))
        .chain(iter::once(
            CascadeGroup::with_rows_when_open(
                self.memory_board_group.state.key.clone(),
                self.memory_board_group.view(
                    config,
                    clock,
                    DrawPlacement::GroupRow(layout),
                    (),
                    &self.host_hardware,
                ),
                open_submenus,
                || {
                    self.memory_board_group
                        .rows_view(&self.host_hardware, config, clock, layout)
                },
            )
            .map(HardwareMenuMessage::MemoryBoard),
        ))
        .chain(
            self.gpu_group
                .cascade_groups(config, clock, layout, open_submenus)
                .into_iter()
                .map(|group| group.map(HardwareMenuMessage::Gpu)),
        )
        .collect()
    }
}
