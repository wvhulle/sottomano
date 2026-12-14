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
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::portable_media_devices::{
    DeviceStorageAccess, PortableMediaDevice, PortableMediaDevices,
};
use sottomano_toml_config::Config;

use super::device_storage::{
    AccessKind, DeviceAccessFromParent, DeviceAccessRow, access_kinds, used_gauge,
    whole_device_used_percent,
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
                        IndicatorState::from(group_state.row_key(&kind.row_name()));
                    stored.prepare(&mut fresh_state);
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
                        .update(message.clone(), config, clock, &self.state)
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
        devices: &'node LatestSourceValue<PortableMediaDevices>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, PortableDeviceMessage>> {
        self.placed_rows(
            devices,
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        devices: &'node LatestSourceValue<PortableMediaDevices>,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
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
                            place,
                            DeviceAccessFromParent {
                                device: &self.device,
                                devices,
                            },
                            &self.state,
                        )
                        .map(move |message| PortableDeviceMessage::Access(kind.clone(), message)),
                )
            })
            .collect()
    }
}

impl PanelNode for PortableDeviceCard {
    type Message = PortableDeviceMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<PortableMediaDevices>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        devices: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, PortableDeviceMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, PortableDeviceMessage> {
            IconGlyph::from(Phosphor::DeviceTablet(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            devices,
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        devices,
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |row_state| row_state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![icon_view(config), self.headline_view(config)]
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
        _parent_state: Self::ParentState<'_>,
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
                let kinds = access_kinds(&self.device);
                NodeAction::Batch(vec![
                    changed,
                    self.rows_update(&kinds, &NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}

impl PortableDeviceCard {
    pub fn name(&self) -> NodeName {
        NodeName::Named(self.device.name.clone().into())
    }

    pub fn card(
        &self,
        devices: &LatestSourceValue<PortableMediaDevices>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> Option<HoverCard> {
        self.access_rows
            .iter()
            .find(|access_row| access_row.kind.row_name() == *row)
            .map(|access_row| {
                access_row.hover_card(
                    config,
                    clock,
                    DeviceAccessFromParent {
                        device: &self.device,
                        devices,
                    },
                    &self.state,
                )
            })
    }
}
