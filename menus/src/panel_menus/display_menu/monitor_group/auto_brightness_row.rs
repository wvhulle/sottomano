use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_commands::screen_brightness_color::clight_calibration_writes;
use sottomano_system_readings::{
    SnapshotSource,
    screen_brightness_color::clight_auto_brightness::{AutoBrightness, BrightnessCalibration},
    system_protocol_clients::dbus_desktop_buses::BusReadError,
};

use super::{MonitorBusRequest, MonitorGroup, MonitorInteraction, MonitorSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        toggle_control::{SwitchPosition, ToggleableSource},
    },
    panel_menus::{display_menu::monitor_group::MonitorGroupNode, menu_routing::PanelMenusMessage},
};

const AUTO_BRIGHTNESS_GLYPH: Phosphor = Phosphor::Eye(Weight::Regular);

pub fn auto_brightness_indicator(brightness: &AutoBrightness) -> GroupIndicator<'_> {
    let (glyph, state): (IconGlyph, _) = match brightness.calibration {
        BrightnessCalibration::FromWebcam => {
            (Phosphor::Eye(Weight::Regular).into(), StatusLook::default())
        }
        BrightnessCalibration::Fixed => (
            Phosphor::EyeSlash(Weight::Regular).into(),
            StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        ),
    };
    GroupIndicator::glyph_only(AutoBrightness::NAME, glyph)
        .with_status_look(state)
        .with_hover_card(Box::new(|_| Vec::new()))
}

impl ToggleableSource for AutoBrightness {
    fn toggled_value(&self) -> Self {
        AutoBrightness {
            calibration: self.calibration.flipped(),
        }
    }

    fn apply_toggle(&self) -> impl Future<Output = Result<(), BusReadError>> + Send + 'static {
        clight_calibration_writes::flip()
    }

    fn switch_position(&self) -> SwitchPosition {
        match self.calibration {
            BrightnessCalibration::FromWebcam => SwitchPosition::On,
            BrightnessCalibration::Fixed => SwitchPosition::Off,
        }
    }

    fn press_action_text(&self) -> &'static str {
        match self.calibration {
            BrightnessCalibration::FromWebcam => {
                "stop setting brightness from webcam light; keep the current level"
            }
            BrightnessCalibration::Fixed => "set brightness from the light the webcam sees",
        }
    }
}

impl MonitorGroup {
    pub(super) fn auto_brightness_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.clight.sample.indicator_rows(
            |held_snapshot| {
                self.wired_auto_brightness_indicator(auto_brightness_indicator(held_snapshot))
                    .on_switch_press(
                        held_snapshot.switch_position(),
                        held_snapshot.press_action_text(),
                        MonitorInteraction::AutoBrightnessPressed,
                    )
                    .when_shown()
            },
            AUTO_BRIGHTNESS_GLYPH.into(),
        )
    }

    fn wired_auto_brightness_indicator<'view>(
        &'view self,
        brightness_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        brightness_indicator
            .with_hover_card(Box::new(move |_| self.clight.hover_card()))
            .refreshed_by(MonitorInteraction::OnBuses(MonitorBusRequest::Refresh(
                MonitorSource::AutoBrightness,
            )))
    }
}

pub struct AutoBrightnessRow<'model> {
    pub group: MonitorGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for AutoBrightnessRow<'model> {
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
