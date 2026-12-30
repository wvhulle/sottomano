use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::{
    Alignment, Element,
    alignment::Horizontal,
    widget::{Space, row},
};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    indicator_drawing::badged,
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        NodeValue, Presence, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_keys::pending_upgrade_indicators::PendingUpgradeKey,
    localized_text::localized_time::LocalizedTimeFormat,
    notification_toasts::ongoing_toast::{SeverityToast, ToastActionButton},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook},
};
use sottomano_system_readings::{
    Source,
    desktop_notifications::notification_data::ActionButtonTone,
    host_machine_identity::{
        fwupd_firmware_upgrades::{
            FirmwareReleaseDate, FirmwareUpgrade, FirmwareUpgradesSource, ReleaseSummary, Urgency,
        },
        udev_hardware_identity::HardwareText,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{FirmwareInstallMessage, PendingUpgradesGroup, PendingUpgradesInput};

fn firmware_upgrades_state(upgrades: &[FirmwareUpgrade]) -> StatusLook {
    StatusLook {
        severity: upgrades
            .iter()
            .map(FirmwareUpgrade::severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

fn firmware_upgrades_section(upgrades: &[FirmwareUpgrade]) -> SectionBody {
    if upgrades.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no firmware upgrades offered".into()),
        };
    }
    SectionBody::from(headed_table(
        [
            ColumnHeading::titled("Vendor").align_x(Horizontal::Left),
            ColumnHeading::titled("Installed"),
            ColumnHeading::titled("Offered"),
            ColumnHeading::titled("Released"),
            ColumnHeading::titled("Urgency").align_x(Horizontal::Left),
            ColumnHeading::titled("Summary").align_x(Horizontal::Left),
        ],
        upgrades.iter().map(firmware_upgrade_table_row),
    ))
}

fn firmware_upgrade_table_row(firmware_upgrade: &FirmwareUpgrade) -> TableRecord<6> {
    TableRecord::with_cells(
        firmware_upgrade.device.clone(),
        [
            match &firmware_upgrade.vendor {
                HardwareText::Reported(vendor) => ValueCell::from(vendor.clone()),
                HardwareText::Unreported => ValueCell::Blank,
            },
            firmware_upgrade.current_version.clone().into(),
            firmware_upgrade.offered_version.clone().into(),
            match firmware_upgrade.offered_released {
                FirmwareReleaseDate::Dated(at) => ValueCell::Time {
                    at,
                    format: LocalizedTimeFormat::Date,
                },
                FirmwareReleaseDate::Undated => ValueCell::Blank,
            },
            match firmware_upgrade.urgency {
                Urgency::Unspecified => ValueCell::Blank,
                stated_urgency => stated_urgency.title().into(),
            },
            match &firmware_upgrade.summary {
                ReleaseSummary::Summarized(summary) => ValueCell::from(summary.clone()),
                ReleaseSummary::Unsummarized => ValueCell::Blank,
            },
        ],
    )
    .level(firmware_upgrade.severity())
}

fn install_command(config: &Config) -> TerminalCommand {
    TerminalCommand::running(
        config,
        ProgramLaunch::new("fwupdmgr", ["update".to_owned()]),
    )
}

fn firmware_upgrades_alert(
    upgrades: &[FirmwareUpgrade],
    config: &Config,
) -> NodeAlert<ChildEvent<FirmwareInstallMessage>> {
    NodeAlert::new(
        firmware_upgrades_state(upgrades),
        ToastSource::State {
            toast: SeverityToast::new(Severity::Warning, "Firmware upgrade available").into(),
            action_buttons: vec![ToastActionButton {
                glyph: Phosphor::DownloadSimple(Weight::Regular).into(),
                button_label: "Install".to_owned(),
                tone: ActionButtonTone::Affirmative,
                on_button_pressed: ChildEvent::Node(FirmwareInstallMessage::Install(
                    install_command(config),
                )),
            }],
        },
    )
    .limited_by(Crossing::AtOrAbove, &Urgency::LIMITS, |urgency| {
        format!("{urgency} urgency")
    })
}

fn firmware_look(firmware: &LatestSourceValue<FirmwareUpgradesSource>) -> StatusLook {
    firmware.get().map_or_else(StatusLook::default, |upgrades| {
        firmware_upgrades_state(upgrades)
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FirmwareUpgradesSection {
    Upgrades,
}

pub struct FirmwareUpgrades {
    pub state: ChildState,
    pub sections: BTreeMap<FirmwareUpgradesSection, SectionNode<FirmwareUpgrades>>,
    pub press_states: PressStates<FirmwareUpgrades, ()>,
}

impl Default for FirmwareUpgrades {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                FirmwareUpgradesSection::Upgrades,
                SectionNode::<FirmwareUpgrades>::listed(
                    FirmwareUpgradesSource::NAME,
                    |_node, input, _config, _clock| {
                        input
                            .firmware
                            .section(|upgrades| firmware_upgrades_section(upgrades))
                    },
                ),
            )]),
            press_states: PressStates {
                current: |_node, _input| PressOffer::Offered(()),
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "run fwupdmgr update in a terminal",
                        respond: |_node, (), _input, config| {
                            GestureResponse::Sends(FirmwareInstallMessage::Install(
                                install_command(config),
                            ))
                        },
                    }],
                )]),
            },
        }
    }
}

impl Display for FirmwareUpgrades {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        PendingUpgradeKey::FirmwareUpgrades.fmt(formatter)
    }
}

impl Index<FirmwareUpgradesSection> for FirmwareUpgrades {
    type Output = SectionNode<FirmwareUpgrades>;

    fn index(&self, section: FirmwareUpgradesSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for FirmwareUpgrades {
    type ChildKey = FirmwareUpgradesSection;
    type Child = SectionNode<FirmwareUpgrades>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = PendingUpgradesInput<'parent>;
    type Message = FirmwareInstallMessage;

    fn child_keys(&self) -> impl Iterator<Item = FirmwareUpgradesSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<PendingUpgradesGroup> for FirmwareUpgrades {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: PendingUpgradesInput<'_>, _clock: Clock) -> Presence {
        NodeValue::from(input.firmware).presence(|upgrades| {
            if upgrades.is_empty() {
                Presence::Unlisted
            } else {
                Presence::Listed
            }
        })
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Circuitry(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: PendingUpgradesInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FirmwareInstallMessage> {
        status_glyph(
            self.node_glyph(),
            self.state
                .indicator()
                .recovery
                .shown_look(firmware_look(input.firmware), clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: PendingUpgradesInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, FirmwareInstallMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(input.firmware).view(config, |_upgrades| Space::new().into()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: PendingUpgradesInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, FirmwareInstallMessage> {
        badged(
            config,
            row![
                self.icon(input, config, clock),
                self.value(input, config, clock)
                    .joined(config.theme.spacing.item_gap)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            input.badge(),
            self.state
                .indicator()
                .recovery
                .shown_look(firmware_look(input.firmware), clock),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: PendingUpgradesInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, FirmwareInstallMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: FirmwareInstallMessage,
        _input: PendingUpgradesInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<FirmwareInstallMessage>> {
        let FirmwareInstallMessage::Install(terminal) = message;
        terminal.into()
    }

    fn reading_changed(
        &mut self,
        input: PendingUpgradesInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<FirmwareInstallMessage>> {
        match input.firmware.get() {
            Some(upgrades) => self.state.raised(
                firmware_upgrades_alert(upgrades, config),
                self.to_string(),
                config,
                clock,
                input.group_state,
            ),
            None => NodeAction::None,
        }
    }
}
