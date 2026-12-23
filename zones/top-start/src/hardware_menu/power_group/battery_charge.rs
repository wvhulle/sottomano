use std::iter::once;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, status_look::StatusLook},
};
use sottomano_system_readings::battery_power_profiles::upower_battery_state::{
    Battery, BatterySource, ChargeStatus,
};
use sottomano_toml_config::{Config, severity::Severity};
use uom::si::{f64::Ratio, ratio::percent};

use super::{PowerRowFromParent, charger_connection::ChargerConnection};

pub const CHARGE_INDICATOR_NAME: &str = "Charge";

pub(super) const BATTERY_CHARGE_GLYPH: Phosphor = Phosphor::BatteryFull(Weight::Regular);

fn capacity_state(capacity: Ratio) -> StatusLook {
    if capacity <= Ratio::new::<percent>(15.0) {
        StatusLook {
            severity: Severity::Critical,
            ..StatusLook::default()
        }
    } else if capacity <= Ratio::new::<percent>(30.0) {
        StatusLook {
            severity: Severity::Warning,
            ..StatusLook::default()
        }
    } else {
        StatusLook::default()
    }
}

pub fn battery_section(battery: &Battery) -> SectionBody {
    SectionBody::from(dictionary_table(
        [
            Some(LabeledValue::new(
                "Level",
                Quantity::share(battery.capacity),
            )),
            (battery.status != ChargeStatus::Unreported)
                .then(|| LabeledValue::new("Status", battery.status.as_str())),
            Some(LabeledValue::new(
                "Remaining",
                Quantity::energy(battery.energy),
            )),
        ]
        .into_iter()
        .flatten(),
    ))
}

pub struct BatteryCharge {
    pub state: IndicatorState,
}

fn battery_look(battery: &Battery) -> StatusLook {
    ChargerConnection::from(battery).status_look(capacity_state(battery.capacity))
}

impl BatteryCharge {
    pub fn charge_alert<Message>(battery: &Battery) -> NodeAlert<Message> {
        NodeAlert::from(battery_look(battery))
    }

    pub fn icon_view<'node, Message: 'node>(
        config: &Config,
        battery: &LatestSourceValue<BatterySource>,
    ) -> Element<'node, Message> {
        let look = match battery.get() {
            Some(battery) => battery_look(battery),
            None => StatusLook::default(),
        };

        match battery.get() {
            Some(battery) => ChargerConnection::from(battery).battery_glyph(battery.capacity),
            None => IconGlyph::from(BATTERY_CHARGE_GLYPH),
        }
        .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    pub fn value_view<'node, Message: 'node>(
        config: &'node Config,
        battery: &'node LatestSourceValue<BatterySource>,
    ) -> Element<'node, Message> {
        NodeValue::from(battery).view(config, |battery| {
            Gauge::new(
                battery.capacity,
                battery_look(battery),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        })
    }
}

impl PanelNode for BatteryCharge {
    type Message = NodeStateMessage;
    type FromParent<'parent> = PowerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| Self::icon_view(config, from_parent.battery))
                    .value(Self::value_view(config, from_parent.battery))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                PanelItem::new(Self::icon_view(config, from_parent.battery))
                    .value(Self::value_view(config, from_parent.battery))
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => Self::value_view(config, from_parent.battery),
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

impl CardedNode for BatteryCharge {
    fn name(&self) -> NodeName {
        NodeName::fixed(CHARGE_INDICATOR_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let battery = from_parent.battery;
        let sections: Vec<Section> = once(battery.section(battery_section))
            .chain(
                battery
                    .get()
                    .into_iter()
                    .flat_map(HardwareIdentity::from)
                    .map(|identity_body| battery.titled_section("Hardware", |_| identity_body)),
            )
            .collect();
        self.gestures(config, from_parent).hover_card(sections)
    }
}
