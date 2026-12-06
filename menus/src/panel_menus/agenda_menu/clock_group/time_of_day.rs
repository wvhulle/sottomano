use std::convert::Infallible;

use iced::futures::Stream;
use sottomano_surfaces::{
    background_runtime::{background_work::first_delivery, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource, delivery_cadence_drivers::PeriodicPolling,
};
use sottomano_toml_config::{Config, panel_pin_setting::PanelPinSetting};

use super::{ClockGroup, ClockInteraction, ClockMessage};
use crate::{
    group_indicators::{
        indicator_controls::IndicatorPinning,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::agenda_menu::clock_group::TICK,
};

const LOCAL_TIME_PIN_SETTING: &str = "panel_menus.agenda.clock.local_time.pin";

pub(super) const LOCAL_TIME_GLYPH: Phosphor = Phosphor::Clock(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime;

impl SnapshotSource for LocalTime {
    type Error = Infallible;
    type StreamInputs = ();

    const NAME: &'static str = "Local time";

    fn delivery_stream((): ()) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        PeriodicPolling::every(TICK).boundary_aligned_deliveries(|| LocalTime)
    }
}

impl LocalTime {
    pub(super) fn hover_card(clock: Clock) -> Vec<Section> {
        let local = clock.local();
        vec![Section::new(
            "Relative to UTC",
            dictionary_table([
                LabeledValue::new("UTC offset", local.format("%:z").to_string()),
                LabeledValue::new("Unix time", local.timestamp().to_string()),
            ]),
        )]
    }
}

pub struct TimeOfDay<'model> {
    pub clock_group: &'model ClockGroup,
}

impl<'model> PanelNode<'model> for TimeOfDay<'model> {
    type Message = ClockMessage;
    type Interaction = ClockInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(LocalTime::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(LOCAL_TIME_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.clock_group
            .time
            .sections_described_by(|_| LocalTime::hover_card(clock))
    }
}

impl<'model> Indicator<'model> for TimeOfDay<'model> {
    type Reading = LocalTime;

    fn reading(&self) -> Held<'model, LocalTime> {
        Held::from(&self.clock_group.time)
    }

    fn readout(
        &self,
        _time: &'model LocalTime,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                LocalizedTimeFormat::TimeOfDay.format(&clock.local(), config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn pinning(&self, config: &Config) -> IndicatorPinning {
        match config.panel_menus.agenda.clock.local_time.pin {
            PanelPinSetting::Forced => IndicatorPinning::ForcedByConfig {
                setting_path: LOCAL_TIME_PIN_SETTING,
            },
            PanelPinSetting::Free => IndicatorPinning::Pinnable,
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClockMessage, ClockInteraction> {
        Refresh::Fetch(first_delivery::<LocalTime>(()).map(ClockMessage::Time))
    }
}
