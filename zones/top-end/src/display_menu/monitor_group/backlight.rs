use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
    rc::Rc,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    node_tree::{
        ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures, Presence,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    slider_control::{ControlMessage, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    shell_theme::engaged_looks::status_glyph,
};
use sottomano_system_readings::{
    Source,
    screen_brightness_color::clightd_backlight::{Backlight, BacklightKind, BacklightsSource},
};
use sottomano_toml_config::Config;

use super::{MonitorGroup, MonitorIndicatorMessage, MonitorInput, output_details::ConnectedOutput};

pub fn face(backlight: &Backlight) -> Phosphor {
    match backlight.kind {
        BacklightKind::Internal => Phosphor::Laptop(Weight::Regular),
        BacklightKind::External => Phosphor::Desktop(Weight::Regular),
    }
}

fn backlight_section(
    backlight: &Backlight,
    brightness: ValueCell,
    output_entries: impl IntoIterator<Item = LabeledValue>,
) -> SectionBody {
    let kind = match backlight.kind {
        BacklightKind::Internal => "Internal",
        BacklightKind::External => "External (DDC)",
    };
    let display_entries = [
        LabeledValue::new("Display", backlight.serial.as_str()),
        LabeledValue::new("Type", kind),
        LabeledValue::new("Brightness", brightness),
    ];
    SectionBody::from(dictionary_table(
        display_entries.into_iter().chain(output_entries),
    ))
}

pub fn known_backlight_section(serial: &str, input: MonitorInput<'_>) -> Section {
    input.readings.backlights.section(|known_backlights| {
        match known_backlights
            .iter()
            .find(|known_backlight| known_backlight.serial == serial)
        {
            Some(backlight) => backlight_section(
                backlight,
                input.readings.sliders[serial].readout_cell(),
                ConnectedOutput::driving(backlight, input.outputs)
                    .iter()
                    .flat_map(ConnectedOutput::entries),
            ),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("this backlight is no longer reported".into()),
            },
        }
    })
}

pub struct BacklightSlider {
    pub state: ChildState,
    pub serial: String,
    pub sections: BTreeMap<BacklightSection, SectionNode<BacklightSlider>>,
    pub press_states: PressStates<BacklightSlider, ()>,
}

impl BacklightSlider {
    pub(crate) fn listed_sections() -> BTreeMap<BacklightSection, SectionNode<BacklightSlider>> {
        BTreeMap::from([
            (
                BacklightSection::Reading,
                SectionNode::<BacklightSlider>::listed(
                    BacklightsSource::NAME,
                    |node, input, _config, _clock| known_backlight_section(&node.serial, input),
                ),
            ),
            (
                BacklightSection::Hardware,
                SectionNode::<BacklightSlider> {
                    title: "Hardware",
                    presence: |node, input| {
                        if node.output_identity(input).identity_rows.is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |node, input, _config, _clock| {
                        input.readings.backlights.section(|_backlights| {
                            SectionBody::from(dictionary_table(
                                node.output_identity(input).identity_rows,
                            ))
                        })
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<BacklightSlider, ()> {
        PressStates {
            current: |_node, _input| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::Scroll,
                    does: "change the value",
                    respond: |node: &BacklightSlider, (), _input, _config| {
                        let changed = node.changed();
                        GestureResponse::Scrolls(Rc::new(move |delta| {
                            changed(ControlMessage::Scroll(delta))
                        }))
                    },
                }],
            )]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BacklightSection {
    Reading,
    Hardware,
}

impl BacklightSlider {
    #[must_use]
    pub fn new(serial: String) -> Self {
        Self {
            state: ChildState::default(),
            serial,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }

    fn changed(&self) -> impl Fn(ControlMessage) -> MonitorIndicatorMessage + 'static {
        let serial = self.serial.clone();
        move |control| MonitorIndicatorMessage::BacklightControlled {
            serial: serial.clone(),
            control,
        }
    }

    fn output_identity(&self, input: MonitorInput<'_>) -> HardwareIdentity {
        let output = input
            .readings
            .backlights
            .get()
            .and_then(|known_backlights| {
                known_backlights
                    .iter()
                    .find(|known_backlight| known_backlight.serial == self.serial)
                    .and_then(|backlight| ConnectedOutput::driving(backlight, input.outputs))
            });
        HardwareIdentity {
            identity_rows: output
                .iter()
                .flat_map(ConnectedOutput::hardware_entries)
                .collect(),
        }
    }
}

impl Display for BacklightSlider {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Backlight {}", self.serial)
    }
}

impl Index<BacklightSection> for BacklightSlider {
    type Output = SectionNode<BacklightSlider>;

    fn index(&self, section: BacklightSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BacklightSlider {
    type ChildKey = BacklightSection;
    type Child = SectionNode<BacklightSlider>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = MonitorInput<'parent>;
    type Message = MonitorIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BacklightSection> {
        self.sections.keys().copied()
    }
}

impl BacklightSlider {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Sun(Weight::Regular).into()
    }
}

impl IndicatorNode<MonitorGroup> for BacklightSlider {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: MonitorInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MonitorIndicatorMessage> {
        let slider = &input.readings.sliders[&self.serial];
        status_glyph(
            slider.effective_icon(),
            slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: MonitorInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, MonitorIndicatorMessage> {
        ControlledValue::Uncontrolled(
            input.readings.sliders[&self.serial]
                .menu_view(config)
                .map(self.changed()),
        )
    }

    fn pinned_view<'node>(
        &'node self,
        input: MonitorInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, MonitorIndicatorMessage> {
        let slider = &input.readings.sliders[&self.serial];
        slider
            .view(
                config,
                SliderShownIndicator {
                    face: slider.indicator_face(config),
                    readout: slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(self.changed())
    }

    fn gestures<'node>(
        &'node self,
        input: MonitorInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, MonitorIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn reading_changed(
        &mut self,
        input: MonitorInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<MonitorIndicatorMessage>> {
        let slider = &input.readings.sliders[&self.serial];
        self.state.raised(
            NodeAlert::new(
                slider.shown_status_look(config),
                ToastSource::Change(slider.change_notice(config)),
            )
            .without_recovery_highlight(),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }
}
