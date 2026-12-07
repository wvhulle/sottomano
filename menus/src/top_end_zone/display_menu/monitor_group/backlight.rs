use std::{collections::HashMap, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::screen_brightness_color::clightd_backlight::{
    Backlight, BacklightKind,
};
use sottomano_toml_config::Config;

use super::output_details::ConnectedOutput;
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    indicator_drawing::readout_view,
    node_tree::{
        CardedNode, GestureResponse, IndicatorState, NodeAction, NodeGesture, NodeGestures,
        NodePlace, NodeStateMessage, PanelItem, PanelNode,
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
    subscribed_snapshot::SubscribedSnapshot,
};

pub fn face(backlight: &Backlight) -> Phosphor {
    match backlight.kind {
        BacklightKind::Internal => Phosphor::Laptop(Weight::Regular),
        BacklightKind::External => Phosphor::Desktop(Weight::Regular),
    }
}

fn hover_card(
    backlight: &Backlight,
    brightness: ValueCell,
    output: Option<&ConnectedOutput>,
) -> Vec<Section> {
    let kind = match backlight.kind {
        BacklightKind::Internal => "Internal",
        BacklightKind::External => "External (DDC)",
    };
    let display_entries = [
        LabeledValue::new("Display", backlight.serial.as_str()),
        LabeledValue::new("Type", kind),
        LabeledValue::new("Brightness", brightness),
    ];
    let output_entries = output.into_iter().flat_map(ConnectedOutput::entries);
    let mut sections = vec![Section::new(
        "Display",
        dictionary_table(display_entries.into_iter().chain(output_entries)),
    )];
    sections.extend(HardwareIdentity {
        identity_rows: output
            .iter()
            .flat_map(|output| output.hardware_entries())
            .collect(),
    });
    sections
}

pub struct BacklightSlider {
    pub serial: String,
    pub slider: SliderControl,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum BacklightMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BacklightMessage {
    fn from(message: NodeStateMessage) -> Self {
        BacklightMessage::State(message)
    }
}

#[derive(Clone, Copy)]
pub struct BacklightInput<'input> {
    pub backlights: &'input SubscribedSnapshot<Vec<Backlight>>,
    pub outputs: &'input HashMap<String, OutputInfo>,
    pub place: NodePlace,
}

impl BacklightSlider {
    pub fn sections(
        &self,
        backlights: &SubscribedSnapshot<Vec<Backlight>>,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Vec<Section> {
        let Some(backlight) = backlights.get().and_then(|known_backlights| {
            known_backlights
                .iter()
                .find(|known_backlight| known_backlight.serial == self.serial)
        }) else {
            return Vec::new();
        };
        backlights.hover_card_with(hover_card(
            backlight,
            self.slider.readout_cell(),
            ConnectedOutput::driving(backlight, outputs).as_ref(),
        ))
    }

    pub fn level_announced(&self, config: &Config, clock: Clock) -> NodeAction<BacklightMessage> {
        self.state.raised(
            NodeAlert::from(self.slider.shown_status_look())
                .with_change_notice(self.slider.change_notice(config.calendar.locale)),
            &self.name(),
            config,
            clock,
        )
    }

    pub fn readout_view<'node, Message: 'node>(&self, config: &Config) -> Element<'node, Message> {
        match readout_view(
            config,
            &self.slider.indicator_face(),
            &self.slider.indicator_readout(config.calendar.locale),
        ) {
            Some(readout) => readout,
            None => Space::new().into(),
        }
    }

    pub fn slider_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, BacklightMessage> {
        self.slider
            .view(
                config,
                SliderShownIndicator {
                    face: self.slider.indicator_face(),
                    readout: self.slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(BacklightMessage::Control)
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, BacklightMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for BacklightSlider {
    type Message = BacklightMessage;
    type Input<'input> = BacklightInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: BacklightInput<'node>,
    ) -> Element<'node, BacklightMessage> {
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => self
                .gestures(config, input)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.slider.menu_view(config).map(BacklightMessage::Control))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                PanelItem::new(self.slider_view(config)).view(&self.state, config)
            }
            NodePlace::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _input: Self::Input<'node>,
    ) -> NodeGestures<'node, BacklightMessage> {
        NodeGestures {
            gestures: self
                .slider
                .expanding_slider
                .press_actions()
                .into_iter()
                .filter(|press_action| press_action.gesture == MouseGesture::Scroll)
                .map(|press_action| NodeGesture {
                    gesture: press_action.gesture,
                    does: press_action.does,
                    response: GestureResponse::Scrolls(Rc::new(|delta| {
                        BacklightMessage::Control(ControlMessage::Scroll(delta))
                    })),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: BacklightMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<BacklightMessage> {
        match message {
            BacklightMessage::Control(control) => {
                self.slider.update(control);
                NodeAction::None
            }
            BacklightMessage::State(message) => self.state.update(message),
        }
    }
}

impl CardedNode for BacklightSlider {
    fn name(&self) -> NodeName {
        NodeName::Named(self.slider.name.clone())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: BacklightInput<'node>,
    ) -> HoverCard {
        self.gestures(config, input)
            .hover_card(self.sections(input.backlights, input.outputs))
    }
}
