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
    background_runtime::{background_work::pushed_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
        vendor_logo::{DistributionIds, VendorLogo},
    },
    indicator_group_identity::NodeName,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    host_machine_identity::hostname1_os_identity::{
        Chassis, OperatingSystemIdentity, OperatingSystemIdentitySource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

pub(super) const KERNEL_NAME: &str = "Kernel";

fn kernel_section(system: &OperatingSystemIdentity) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned(
            "The kernel drives this host's hardware and runs every process above it; a new \
             version takes effect after a reboot."
                .into(),
        ),
        content: SectionContent::Table(dictionary_table(
            [
                Some(LabeledValue::new("Host", system.hostname.clone())),
                Some(LabeledValue::new("Kernel", system.kernel.clone())),
                Some(LabeledValue::new("OS", system.operating_system.clone())),
                match system.chassis {
                    Chassis::Undetermined => None,
                    known_chassis => {
                        Some(LabeledValue::new("Chassis", known_chassis.stored_name()))
                    }
                },
                Some(LabeledValue::new(
                    "Wiki",
                    ValueCell::BrandedLink {
                        label: "Kernel".to_owned(),
                        url: "https://wiki.archlinux.org/title/Kernel".to_owned(),
                        glyph: SimpleIcon::ArchLinux.into(),
                    },
                )),
            ]
            .into_iter()
            .flatten(),
        )),
    }
}

pub struct KernelRow {
    pub system: LatestSourceValue<OperatingSystemIdentitySource>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum KernelMessage {
    System(
        Result<
            Arc<OperatingSystemIdentity>,
            <OperatingSystemIdentitySource as Source>::SourceError,
        >,
    ),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for KernelMessage {
    fn from(message: NodeStateMessage) -> Self {
        KernelMessage::State(message)
    }
}

impl KernelRow {
    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.system.get() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn icon_view<'node>(&self, config: &Config) -> Element<'node, KernelMessage> {
        let glyph = match self.system.get() {
            Some(system) => DistributionIds {
                distribution_names: &system.distribution_ids,
            }
            .vendor_logo()
            .glyph_or(IconGlyph::from(Phosphor::LinuxLogo(Weight::Regular))),
            None => IconGlyph::from(Phosphor::LinuxLogo(Weight::Regular)),
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, KernelMessage> {
        NodeValue::from(&self.system).view(config, |system| {
            if system.kernel.is_empty() {
                Space::new().into()
            } else {
                panel_text(&config.theme.font, system.kernel.clone()).into()
            }
        })
    }
}

impl PanelNode for KernelRow {
    type Message = KernelMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, KernelMessage> {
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
        message: KernelMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<KernelMessage> {
        match message {
            KernelMessage::System(delivery) => {
                self.system.receive_pushed(delivery);
                NodeAction::None
            }
            KernelMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<KernelMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    pushed_subscription(OperatingSystemIdentitySource { system_bus })
                })
                .map(KernelMessage::System),
        }
    }
}

impl CardedNode for KernelRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(KERNEL_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = { self.system.section(kernel_section) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
