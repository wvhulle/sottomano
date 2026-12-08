use std::rc::Rc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::readout_view,
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
    slider_control::{ControlMessage, SliderControl, SliderShownIndicator},
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{
            Section, SectionBody, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_readings::screen_brightness_color::gammarelay_color_temperature::ColorTemperature;
use sottomano_toml_config::Config;

pub struct GammaSlider {
    pub setting_label: &'static str,
    pub slider: SliderControl,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum GammaSliderMessage {
    Control(ControlMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GammaSliderMessage {
    fn from(message: NodeStateMessage) -> Self {
        GammaSliderMessage::State(message)
    }
}

impl GammaSlider {
    pub fn presence(&self, gamma: &SubscribedSnapshot<ColorTemperature>) -> Presence {
        match NodeValue::from(gamma) {
            NodeValue::Fresh(_) | NodeValue::Stale(_) => Presence::Listed,
            NodeValue::Missing(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    pub fn section(&self, gamma: &SubscribedSnapshot<ColorTemperature>) -> Section {
        gamma.section(|_| {
            SectionBody::from(dictionary_table([LabeledValue::new(
                self.setting_label,
                self.slider.readout_cell(),
            )]))
        })
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, GammaSliderMessage> {
        status_glyph(
            self.slider.effective_icon(),
            self.slider.shown_status_look(),
            config.theme.font.icon_size_px,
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
}

impl PanelNode for GammaSlider {
    type Message = GammaSliderMessage;
    type FromParent<'parent> = &'parent SubscribedSnapshot<ColorTemperature>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GammaSliderMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => self
                .gestures(config, from_parent)
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(
                            self.slider
                                .menu_view(config)
                                .map(GammaSliderMessage::Control),
                        )
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                self.slider
                    .view(
                        config,
                        SliderShownIndicator {
                            face: self.slider.indicator_face(),
                            readout: self.slider.indicator_readout(config.calendar.locale),
                        },
                    )
                    .map(GammaSliderMessage::Control),
            )
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => Space::new().into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, GammaSliderMessage> {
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
                        GammaSliderMessage::Control(ControlMessage::Scroll(delta))
                    })),
                })
                .collect(),
        }
    }

    fn update(
        &mut self,
        message: GammaSliderMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GammaSliderMessage> {
        match message {
            GammaSliderMessage::Control(control) => {
                self.slider.update(control);
                NodeAction::None
            }
            GammaSliderMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for GammaSlider {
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
        self.gestures(config, from_parent)
            .hover_card([self.section(from_parent)])
    }
}
