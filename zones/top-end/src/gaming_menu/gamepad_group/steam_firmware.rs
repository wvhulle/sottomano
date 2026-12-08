use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBadge, SectionBody, SectionContent, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{InputRoute, PhysicalGamepadLink},
    steam_input_facts::{FirmwareStatus, SteamInputFacts},
};
use sottomano_toml_config::{Config, severity::Severity};

use super::ControllerRowFromParent;

pub(super) const STEAM_FIRMWARE_NAME: &str = "Firmware update";

pub struct SteamFirmware {
    pub facts: SteamInputFacts,
}

impl SteamFirmware {
    #[must_use]
    pub fn has_pending_update(facts: &SteamInputFacts) -> bool {
        facts.controller_firmware == FirmwareStatus::UpdatePending
            || facts.dongle_firmware == FirmwareStatus::UpdatePending
    }

    fn glyph(&self) -> Phosphor {
        Phosphor::ArrowCircleUp(Weight::Regular)
    }

    fn status_look(&self) -> StatusLook {
        StatusLook {
            activity: Activity::On,
            severity: Severity::Warning,
        }
    }

    fn label(&self) -> Option<String> {
        Some("firmware update".to_owned())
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
}

impl From<&SteamFirmware> for SectionBody {
    fn from(steam_firmware: &SteamFirmware) -> Self {
        SectionBody {
            caption: Caption::Captioned(
                "Steam's hardware updater found newer firmware during its last check.".into(),
            ),
            content: SectionContent::Table(dictionary_table(steam_firmware.pending_hardware())),
        }
    }
}

impl SteamFirmware {
    pub(super) fn pending(link: &PhysicalGamepadLink) -> Option<Self> {
        let InputRoute::SteamInput(facts) = link.input_route else {
            return None;
        };
        SteamFirmware::has_pending_update(&facts).then_some(SteamFirmware { facts })
    }
}

pub struct SteamFirmwareRow {
    pub state: IndicatorState,
}

impl SteamFirmwareRow {}

impl PanelNode for SteamFirmwareRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let Some(shown) = SteamFirmware::pending(from_parent.link) else {
            return Space::new().into();
        };
        let glyph = shown.glyph();
        let look = shown.status_look();
        let label = shown.label();
        let icon_size_px = config.theme.font.icon_size_px;
        let value = move || -> Element<'node, NodeStateMessage> {
            match label.clone() {
                Some(label) => panel_text(&config.theme.font, label)
                    .style(look.text_style())
                    .into(),
                None => Space::new().into(),
            }
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let menu_row = MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            status_glyph(
                                IconGlyph::from(glyph),
                                look.engaged_as(engagement),
                                icon_size_px,
                            )
                        })
                        .value(value())
                        .toggles(self.state.toggles(config, parent_state)),
                );
                menu_row.view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => {
                PanelItem::new(status_glyph(IconGlyph::from(glyph), look, icon_size_px))
                    .value(value())
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => value(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for SteamFirmwareRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(STEAM_FIRMWARE_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            SteamFirmware::pending(from_parent.link).map(|firmware| Section {
                title: "Firmware",
                badge: SectionBadge::ShellBuilt,
                body: SectionBody::from(&firmware),
            })
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
