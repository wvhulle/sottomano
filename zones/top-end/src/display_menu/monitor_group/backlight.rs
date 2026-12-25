use std::{collections::HashMap, iter::once, rc::Rc};

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::{NodeAlert, ToastSource},
    indicator_drawing::readout_view,
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode, ToastingState,
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::screen_brightness_color::clightd_backlight::{
    Backlight, BacklightKind, BacklightsSource,
};
use sottomano_toml_config::Config;

use super::output_details::ConnectedOutput;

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

pub struct BacklightSlider {
    pub serial: String,
    pub slider: SliderControl,
    pub state: ToastingState,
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
pub struct BacklightFromParent<'parent> {
    pub backlights: &'parent LatestSourceValue<BacklightsSource>,
    pub outputs: &'parent HashMap<String, OutputInfo>,
}

impl BacklightSlider {
    pub fn section(
        &self,
        backlights: &LatestSourceValue<BacklightsSource>,
        outputs: &HashMap<String, OutputInfo>,
    ) -> Section {
        backlights.section(|known_backlights| {
            match known_backlights
                .iter()
                .find(|known_backlight| known_backlight.serial == self.serial)
            {
                Some(backlight) => backlight_section(
                    backlight,
                    self.slider.readout_cell(),
                    ConnectedOutput::driving(backlight, outputs)
                        .iter()
                        .flat_map(ConnectedOutput::entries),
                ),
                None => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph(
                        "this backlight is no longer reported".into(),
                    ),
                },
            }
        })
    }

    fn output_identity(
        &self,
        backlights: &LatestSourceValue<BacklightsSource>,
        outputs: &HashMap<String, OutputInfo>,
    ) -> HardwareIdentity {
        let output = backlights.get().and_then(|known_backlights| {
            known_backlights
                .iter()
                .find(|known_backlight| known_backlight.serial == self.serial)
                .and_then(|backlight| ConnectedOutput::driving(backlight, outputs))
        });
        HardwareIdentity {
            identity_rows: output
                .iter()
                .flat_map(super::output_details::ConnectedOutput::hardware_entries)
                .collect(),
        }
    }

    pub fn level_announced(
        &mut self,
        config: &Config,
        clock: Clock,
        parent_state: &GroupState,
    ) -> NodeAction<BacklightMessage> {
        self.state.raised(
            &NodeAlert::new(
                self.slider.shown_status_look(config),
                ToastSource::Change(self.slider.change_notice(config)),
            )
            .without_recovery_highlight(),
            &self.name(),
            config,
            clock,
            parent_state,
        )
    }

    pub fn readout_view<'node, Message: 'node>(&self, config: &Config) -> Element<'node, Message> {
        match readout_view(
            config,
            &self.slider.indicator_face(config),
            &self.slider.indicator_readout(config.calendar.locale),
        ) {
            Some(readout) => readout,
            None => Space::new().into(),
        }
    }

    fn slider_view<'node>(&'node self, config: &'node Config) -> Element<'node, BacklightMessage> {
        self.slider
            .view(
                config,
                SliderShownIndicator {
                    face: self.slider.indicator_face(config),
                    readout: self.slider.indicator_readout(config.calendar.locale),
                },
            )
            .map(BacklightMessage::Control)
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, BacklightMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(config),
            config.theme.font.icon_size_px,
        )
    }
}

impl PanelNode for BacklightSlider {
    type Message = BacklightMessage;
    type FromParent<'parent> = BacklightFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BacklightMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.slider.menu_view(config).map(BacklightMessage::Control))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.slider_view(config)).view(
                &self.state.indicator,
                parent_state,
                config,
            ),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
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
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BacklightMessage> {
        match message {
            BacklightMessage::Control(control) => {
                self.slider.update(control);
                NodeAction::None
            }
            BacklightMessage::State(message) => self.state.update(message, parent_state),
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
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card(
            once(self.section(from_parent.backlights, from_parent.outputs)).chain(
                self.output_identity(from_parent.backlights, from_parent.outputs)
                    .into_iter()
                    .map(|identity_body| {
                        from_parent
                            .backlights
                            .titled_section("Hardware", |_| identity_body)
                    }),
            ),
        )
    }
}
