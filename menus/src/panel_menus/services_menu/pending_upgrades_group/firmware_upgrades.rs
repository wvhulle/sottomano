use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::ValueCell,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    notification_toasts::ongoing_toast::{OngoingToastActionButton, SeverityToast},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::host_machine_identity::{
    fwupd_firmware_upgrades::{FirmwareReleaseDate, FirmwareUpgrade, ReleaseSummary, Urgency},
    udev_hardware_identity::HardwareText,
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{PendingUpgradesGroup, PendingUpgradesInteraction, PendingUpgradesMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
    panel_node::{Held, Indicator, PanelNode, Presence, Press},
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

pub(super) fn firmware_upgrades_hover_card(upgrades: &[FirmwareUpgrade]) -> Vec<Section> {
    vec![Section::new(
        LABEL,
        headed_table(
            [
                ColumnHeading::titled("Vendor").align_x(Horizontal::Left),
                ColumnHeading::titled("Installed"),
                ColumnHeading::titled("Offered"),
                ColumnHeading::titled("Released"),
                ColumnHeading::titled("Urgency").align_x(Horizontal::Left),
                ColumnHeading::titled("Summary").align_x(Horizontal::Left),
            ],
            upgrades.iter().map(firmware_upgrade_table_row),
        ),
    )]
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

pub struct FirmwareUpgrades<'model> {
    pub pending_upgrades: &'model PendingUpgradesGroup,
    pub install: PendingUpgradesInteraction,
}

impl<'model> PanelNode<'model> for FirmwareUpgrades<'model> {
    type Message = PendingUpgradesMessage;
    type Interaction = PendingUpgradesInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(LABEL)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Circuitry(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.pending_upgrades
            .firmware
            .sections_described_by(|upgrades| firmware_upgrades_hover_card(upgrades))
    }
}

impl<'model> Indicator<'model> for FirmwareUpgrades<'model> {
    type Reading = Vec<FirmwareUpgrade>;

    fn reading(&self) -> Held<'model, Vec<FirmwareUpgrade>> {
        Held::from(&self.pending_upgrades.firmware)
    }

    fn listed(&self, upgrades: &'model Vec<FirmwareUpgrade>) -> Presence {
        if upgrades.is_empty() {
            Presence::Unlisted
        } else {
            Presence::Listed
        }
    }

    fn readout(
        &self,
        upgrades: &'model Vec<FirmwareUpgrade>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match firmware_upgrades_badge(upgrades) {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        upgrades: &'model Vec<FirmwareUpgrade>,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(LABEL, firmware_upgrades_state(upgrades))
            .limited_by(Crossing::AtOrAbove, &Urgency::LIMITS, |urgency| {
                format!("{urgency} urgency")
            })
            .with_state_toast(SeverityToast::new(
                Severity::Warning,
                "Firmware upgrade available",
            ))
            .with_action_buttons([OngoingToastActionButton {
                button_label: "Install".to_owned(),
                severity: Severity::Good,
                on_button_pressed: self.install.clone(),
            }])
    }

    fn pressed(
        &self,
        _upgrades: &'model Vec<FirmwareUpgrade>,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, PendingUpgradesInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: "run fwupdmgr update in a terminal",
                interaction: self.install.clone(),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
