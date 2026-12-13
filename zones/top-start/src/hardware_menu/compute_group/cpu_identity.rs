use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::{background_work::read_once_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        vendor_logo::VendorLogo,
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::udev_hardware_identity::{HardwareText, HostHardware},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

pub const CPU_IDENTITY_NAME: &str = "CPU model";

pub struct CpuIdentity {
    pub hardware: LatestSourceValue<HostHardware>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CpuIdentityMessage {
    Hardware(Box<Result<Arc<HostHardware>, <HostHardware as Source>::SourceError>>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuIdentityMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuIdentityMessage::State(message)
    }
}

impl CpuIdentity {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self
            .hardware
            .get()
            .map(|hardware| &hardware.cpu.identity.name)
        {
            Some(HardwareText::Reported(_)) => Presence::Listed,
            Some(HardwareText::Unreported) | None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, CpuIdentityMessage> {
        let vendor_logo = self
            .hardware
            .get()
            .and_then(|hardware| hardware.cpu.identity.vendor.vendor_logo());
        vendor_logo
            .map_or_else(
                || IconGlyph::from(Phosphor::IdentificationCard(Weight::Regular)),
                IconGlyph::from,
            )
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, CpuIdentityMessage> {
        NodeValue::from(&self.hardware).view(config, |hardware| {
            match &hardware.cpu.architecture.microarchitecture {
                HardwareText::Reported(microarchitecture) => {
                    panel_text(&config.theme.font, microarchitecture.clone()).into()
                }
                HardwareText::Unreported => Space::new().into(),
            }
        })
    }
}

impl PanelNode for CpuIdentity {
    type Message = CpuIdentityMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuIdentityMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: CpuIdentityMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CpuIdentityMessage> {
        match message {
            CpuIdentityMessage::Hardware(delivery) => {
                self.hardware.receive_read_once(*delivery);
                NodeAction::None
            }
            CpuIdentityMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<CpuIdentityMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(read_once_subscription::<HostHardware>)
                .map(|delivery| CpuIdentityMessage::Hardware(Box::new(delivery))),
        }
    }
}

impl CardedNode for CpuIdentity {
    fn name(&self) -> NodeName {
        NodeName::fixed(CPU_IDENTITY_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([self
            .hardware
            .section(|hardware| SectionBody::from(&hardware.cpu))])
    }
}
