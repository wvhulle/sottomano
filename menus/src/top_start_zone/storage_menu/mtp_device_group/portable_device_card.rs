use std::mem;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, Space, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::portable_media_devices::{DeviceStorageAccess, PortableMediaDevice};
use sottomano_toml_config::Config;

use super::device_storage::{
    AccessKind, DeviceAccessRow, access_kinds, used_gauge, whole_device_used_percent,
};
use crate::group_indicators::node_tree::{
    GroupState, HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage,
    PanelItem, PanelNode, PinState, PlacedReading, RestoredStates,
};

pub struct PortableDeviceCard {
    pub device: PortableMediaDevice,
    pub access_rows: Vec<DeviceAccessRow>,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum PortableDeviceMessage {
    Access(AccessKind, NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for PortableDeviceMessage {
    fn from(message: NodeStateMessage) -> Self {
        PortableDeviceMessage::State(message)
    }
}

impl PortableDeviceCard {
    #[must_use]
    pub fn new(device: PortableMediaDevice, identity: IndicatorGroupIdentity) -> Self {
        Self {
            device,
            access_rows: Vec::new(),
            stored: RestoredStates::Unrestored,
            state: GroupState::from(identity),
        }
    }

    pub fn reconcile_rows(&mut self, device: PortableMediaDevice) {
        self.device = device;
        let mut previous_rows = mem::take(&mut self.access_rows);
        let group_state = &self.state;
        let stored = &self.stored;
        self.access_rows = access_kinds(&self.device)
            .into_iter()
            .map(|kind| {
                if let Some(position) = previous_rows
                    .iter()
                    .position(|access_row| access_row.kind == kind)
                {
                    previous_rows.swap_remove(position)
                } else {
                    let mut fresh_state =
                        IndicatorState::from(group_state.row_key(kind.row_name()));
                    stored.prepare(&mut fresh_state, &group_state.setting());
                    DeviceAccessRow {
                        state: fresh_state,
                        kind,
                    }
                }
            })
            .collect();
    }

    fn rows_update(
        &mut self,
        kinds: &[AccessKind],
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PortableDeviceMessage> {
        NodeAction::Batch(
            self.access_rows
                .iter_mut()
                .filter(|access_row| kinds.contains(&access_row.kind))
                .map(|access_row| {
                    let kind = access_row.kind.clone();
                    access_row
                        .update(message.clone(), config, clock)
                        .map(move |message| PortableDeviceMessage::Access(kind.clone(), message))
                })
                .collect(),
        )
    }

    fn headline_view<'node>(&self, config: &'node Config) -> Element<'node, PortableDeviceMessage> {
        match &self.device.storage_access {
            DeviceStorageAccess::Unlocked(_) => {
                used_gauge(config, whole_device_used_percent(&self.device))
            }
            DeviceStorageAccess::Locked | DeviceStorageAccess::HeldByAnotherProgram => {
                Space::new().into()
            }
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PortableDeviceMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_row_state| true,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, PortableDeviceMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.access_rows
            .iter()
            .filter(|access_row| shown(&access_row.state))
            .map(|access_row| {
                let kind = access_row.kind.clone();
                placed(
                    &access_row.state,
                    access_row
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.device,
                                place,
                            },
                        )
                        .map(move |message| PortableDeviceMessage::Access(kind.clone(), message)),
                )
            })
            .collect()
    }
}

impl PanelNode for PortableDeviceCard {
    type Message = PortableDeviceMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, PortableDeviceMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, PortableDeviceMessage> {
            IconGlyph::from(Phosphor::DeviceTablet(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |row_state| row_state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![icon_view(config), self.headline_view(config)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: PortableDeviceMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PortableDeviceMessage> {
        match message {
            PortableDeviceMessage::Access(kind, message) => {
                self.rows_update(&[kind], &message, config, clock)
            }
            PortableDeviceMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                let kinds = access_kinds(&self.device);
                NodeAction::Batch(vec![
                    restored,
                    self.rows_update(&kinds, &message, config, clock),
                ])
            }
            PortableDeviceMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                let kinds = access_kinds(&self.device);
                NodeAction::Batch(vec![
                    changed,
                    self.rows_update(&kinds, &inherit, config, clock),
                ])
            }
        }
    }
}

impl HoverCarded for PortableDeviceCard {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::Named(self.device.name.clone().into())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        match self
            .access_rows
            .iter()
            .find(|access_row| access_row.kind.row_name() == *row)
        {
            Some(access_row) => NodeCard::described(
                access_row.sections(&self.device),
                &access_row.gestures(
                    config,
                    PlacedReading {
                        reading: &self.device,
                        place: NodePlace::PanelItem,
                    },
                ),
            ),
            None => NodeCard::default(),
        }
    }
}
