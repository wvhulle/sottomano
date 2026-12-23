use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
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
use sottomano_system_readings::host_machine_identity::udev_hardware_identity::{
    HardwareText, HostHardwareSource,
};
use sottomano_toml_config::Config;

pub const CPU_IDENTITY_NAME: &str = "CPU model";

pub struct CpuIdentity {
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum CpuIdentityMessage {
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CpuIdentityMessage {
    fn from(message: NodeStateMessage) -> Self {
        CpuIdentityMessage::State(message)
    }
}

impl CpuIdentity {
    #[must_use]
    pub fn presence(hardware: &LatestSourceValue<HostHardwareSource>) -> Presence {
        match hardware.get().map(|hardware| &hardware.cpu.identity.name) {
            Some(HardwareText::Reported(_)) => Presence::Listed,
            Some(HardwareText::Unreported) | None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(
        hardware: &LatestSourceValue<HostHardwareSource>,
        config: &Config,
    ) -> Element<'node, CpuIdentityMessage> {
        let unbranded_glyph = IconGlyph::from(Phosphor::IdentificationCard(Weight::Regular));
        hardware
            .get()
            .map_or(unbranded_glyph, |hardware| {
                hardware
                    .cpu
                    .identity
                    .vendor
                    .vendor_logo()
                    .glyph_or(unbranded_glyph)
            })
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value_view<'node>(
        hardware: &'node LatestSourceValue<HostHardwareSource>,
        config: &'node Config,
    ) -> Element<'node, CpuIdentityMessage> {
        NodeValue::from(hardware).view(config, |hardware| {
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
    type FromParent<'parent> = &'parent LatestSourceValue<HostHardwareSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        hardware: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CpuIdentityMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(hardware, config))
                    .value(Self::value_view(hardware, config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(Self::icon_view(hardware, config))
                .value(Self::value_view(hardware, config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Self::value_view(hardware, config),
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
            CpuIdentityMessage::State(message) => self.state.update(message, parent_state),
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
        self.gestures(config, from_parent)
            .hover_card([from_parent.section(|hardware| SectionBody::from(&hardware.cpu))])
    }
}
