use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{InputRoute, PhysicalGamepadLink},
    steam_input_facts::{FirmwareStatus, SteamInputFacts},
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
};

pub struct SteamFirmwareIndicator {
    pub facts: SteamInputFacts,
}

impl SteamFirmwareIndicator {
    #[must_use]
    pub fn has_pending_update(facts: &SteamInputFacts) -> bool {
        facts.controller_firmware == FirmwareStatus::UpdatePending
            || facts.dongle_firmware == FirmwareStatus::UpdatePending
    }

    fn pending_hardware(&self) -> Vec<LabeledValue> {
        [
            (self.facts.controller_firmware, "Controller"),
            (self.facts.dongle_firmware, "Puck dongle"),
        ]
        .into_iter()
        .filter(|(status, _)| *status == FirmwareStatus::UpdatePending)
        .map(|(_, hardware)| LabeledValue::new(hardware, "update available"))
        .collect()
    }

    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(
            "Firmware update",
            Phosphor::ArrowCircleUp(Weight::Regular).into(),
        )
        .with_severity(Severity::Warning)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled("firmware update".to_owned()),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| {
            vec![
                Section::new("Firmware", dictionary_table(self.pending_hardware())),
                Section::new(
                    "Reported by Steam",
                    SectionWidget::paragraph(
                        "Steam's hardware updater found newer firmware during its last check."
                            .to_owned(),
                    ),
                ),
            ]
        }))
    }
}

impl SteamFirmwareIndicator {
    pub(super) fn firmware_rows<'view>(link: &PhysicalGamepadLink) -> Vec<GroupIndicator<'view>> {
        let InputRoute::SteamInput(facts) = link.input_route else {
            return Vec::new();
        };
        if !SteamFirmwareIndicator::has_pending_update(&facts) {
            return Vec::new();
        }
        vec![SteamFirmwareIndicator { facts }.indicator()]
    }
}

pub struct SteamFirmwareRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SteamFirmwareRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
