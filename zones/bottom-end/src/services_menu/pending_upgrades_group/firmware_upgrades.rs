use std::borrow::Cow;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{
    Alignment, Element,
    alignment::Horizontal,
    widget::{Space, row},
};
use sottomano_compositor_model::program_launches::ProgramLaunch;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, NodeAction, NodeGesture,
        NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode, ToastingState,
    },
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, terminal_command::TerminalCommand},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, headed_table, shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    notification_toasts::ongoing_toast::{SeverityToast, ToastActionButton},
    shell_theme::{
        alert_recovery::ShownLook, engaged_looks::status_glyph, menu_row_metrics::menu_metrics,
        status_look::StatusLook,
    },
};
use sottomano_system_readings::{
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

pub const LABEL: &str = "Firmware upgrades";

pub(super) fn firmware_upgrades_state(upgrades: &[FirmwareUpgrade]) -> StatusLook {
    StatusLook {
        severity: upgrades
            .iter()
            .map(FirmwareUpgrade::severity)
            .max()
            .unwrap_or_default(),
        ..StatusLook::default()
    }
}

pub(super) fn firmware_upgrades_badge(upgrades: &[FirmwareUpgrade]) -> usize {
    upgrades.len()
}

pub(super) fn firmware_upgrades_section(upgrades: &[FirmwareUpgrade]) -> SectionBody {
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

pub fn install_command(config: &Config) -> TerminalCommand {
    TerminalCommand::running(
        config,
        ProgramLaunch::new("fwupdmgr", ["update".to_owned()]),
    )
}

pub fn firmware_upgrades_alert(
    upgrades: &[FirmwareUpgrade],
    config: &Config,
) -> NodeAlert<FirmwareUpgradesMessage> {
    NodeAlert::new(
        firmware_upgrades_state(upgrades),
        ToastSource::State {
            toast: SeverityToast::new(Severity::Warning, "Firmware upgrade available").into(),
            action_buttons: vec![ToastActionButton {
                glyph: Phosphor::DownloadSimple(Weight::Regular).into(),
                button_label: "Install".to_owned(),
                tone: ActionButtonTone::Affirmative,
                on_button_pressed: FirmwareUpgradesMessage::Install(install_command(config)),
            }],
        },
    )
    .limited_by(Crossing::AtOrAbove, &Urgency::LIMITS, |urgency| {
        format!("{urgency} urgency")
    })
}

pub struct FirmwareUpgrades {
    pub state: ToastingState,
}

#[derive(Debug, Clone)]
pub enum FirmwareUpgradesMessage {
    Install(TerminalCommand),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FirmwareUpgradesMessage {
    fn from(message: NodeStateMessage) -> Self {
        FirmwareUpgradesMessage::State(message)
    }
}

impl FirmwareUpgrades {
    fn badge(firmware: &LatestSourceValue<FirmwareUpgradesSource>) -> ReadoutBadge {
        match firmware
            .get()
            .map_or(0, |upgrades| firmware_upgrades_badge(upgrades))
        {
            0 => ReadoutBadge::Unbadged,
            count => ReadoutBadge::Counted(count),
        }
    }
}

impl PanelNode for FirmwareUpgrades {
    type Message = FirmwareUpgradesMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<FirmwareUpgradesSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FirmwareUpgradesMessage> {
        fn value_view<'node>(
            config: &'node Config,
            firmware: &'node LatestSourceValue<FirmwareUpgradesSource>,
        ) -> Element<'node, FirmwareUpgradesMessage> {
            NodeValue::from(firmware).view(config, |_upgrades| Space::new().into())
        }

        fn icon_view<'node>(
            config: &Config,
            look: ShownLook,
        ) -> Element<'node, FirmwareUpgradesMessage> {
            status_glyph(
                Phosphor::Circuitry(Weight::Regular).into(),
                look,
                config.theme.font.icon_size_px,
            )
        }

        let look = from_parent
            .get()
            .map_or_else(StatusLook::default, |upgrades| {
                firmware_upgrades_state(upgrades)
            });
        let look = self.state.indicator.recovery.shown_look(look, clock);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, look))
                        .value(value_view(config, from_parent))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(badged(
                config,
                row![icon_view(config, look), value_view(config, from_parent)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
                FirmwareUpgrades::badge(from_parent),
                look,
            ))
            .pressed_by(self.gestures(config, from_parent))
            .view(&self.state.indicator, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn gestures<'node>(
        &'node self,
        config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, FirmwareUpgradesMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("run fwupdmgr update in a terminal"),
                response: GestureResponse::Sends(FirmwareUpgradesMessage::Install(
                    install_command(config),
                )),
            }],
        }
    }

    fn update(
        &mut self,
        message: FirmwareUpgradesMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<FirmwareUpgradesMessage> {
        match message {
            FirmwareUpgradesMessage::Install(terminal) => terminal.into(),
            FirmwareUpgradesMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for FirmwareUpgrades {
    fn name(&self) -> NodeName {
        NodeName::fixed(LABEL)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let firmware = from_parent;
        let sections = { firmware.section(|upgrades| firmware_upgrades_section(upgrades)) };
        self.gestures(config, from_parent).hover_card([sections])
    }
}
