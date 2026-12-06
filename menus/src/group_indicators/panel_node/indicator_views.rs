use corredo::{
    engagement::Engagement,
    orientation::Axis,
    panel_button::panel_button,
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout, NestedMenuOpenTrigger},
    theming::secondary_text_color,
    transitions::reveal,
    value_controls::SwitchResponse,
};
use iced::{
    Alignment, Element, Padding,
    widget::{Row, Space, container, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    desktop_panels::panel_screen_edge::panel_edge,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{HoverTarget, IndicatorKey, hoverable},
    shell_theme::{
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_toml_config::{Config, screen_edges::Position, severity::Severity};

use super::{
    DynIndicator, IconPlace, NodeKey, NodeOpening,
    indicator::{ValuePlace, ValueView},
};
use crate::{
    group_indicators::{
        group_events::GroupEvent,
        indicator_controls::{IndicatorPowerControl, RowScroll, indicator_toggle_switch},
        indicator_drawing::{IndicatorFace, NodeIcon, badged, face_icon},
        indicator_gestures::{menu_row_pressed_by, panel_element_pressed_by},
    },
    group_menus::{
        group_menu_state::{
            GroupMenuMessage, GroupMenuPin, IndicatorPin, NodeStates, PanelPin, PanelPinDuration,
            family_topic,
        },
        group_menu_view::menu_event,
        menu_rows::group_menu_entries::{PinState, bell_toggle, pin_toggle},
    },
};

impl<'model> dyn DynIndicator<'model> + 'model {
    fn switched(
        &self,
        config: &'model Config,
        content: Element<'model, GroupEvent>,
    ) -> Element<'model, GroupEvent> {
        let power_indicator = match self.power_control(config) {
            IndicatorPowerControl::Absent => return content,
            IndicatorPowerControl::Switch(switch_position) => {
                indicator_toggle_switch(config, switch_position, SwitchResponse::Pressable)
            }
            IndicatorPowerControl::StopGlyph => IconGlyph::from(Phosphor::Stop(Weight::Fill))
                .view(config.theme.font.icon_size_px, secondary_text_color),
        };
        row![content, power_indicator]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into()
    }

    fn panel_content(&self, config: &'model Config, clock: Clock) -> Element<'model, GroupEvent> {
        let face = self.face(config, clock);
        let icon = face_icon(config, &face).unwrap_or_else(|| Row::new().into());
        let sample = match self.value_view(config, ValuePlace::PanelItem, clock) {
            ValueView::Whole(whole) => {
                return panel_element_pressed_by(whole, &self.gestures(config));
            }
            ValueView::Shown(value) => row![icon, value]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            ValueView::Empty => icon,
        };
        let badged_sample = match face.status_look {
            StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            } => sample,
            look => badged(config, sample, self.badge(config, clock), look),
        };
        panel_element_pressed_by(self.switched(config, badged_sample), &self.gestures(config))
    }

    pub fn panel_view(
        &self,
        hover_target: HoverTarget,
        config: &'model Config,
        panel_position: Position,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        hoverable(
            NestedMenuOpenTrigger::Hover,
            panel_button(
                |_| self.panel_content(config, clock),
                panel_edge(panel_position),
            )
            .into(),
            hover_target,
            GroupEvent::from,
        )
    }

    #[must_use]
    pub fn hover_target(
        &self,
        key: IndicatorKey,
        config: &Config,
        node_states: &NodeStates,
    ) -> HoverTarget {
        match node_states.row_pin(
            family_topic(key.group.family),
            key.clone(),
            self.pinning(config),
        ) {
            IndicatorPin::Pinned(panel_pin) => HoverTarget::PinnedOnPanel(Box::new(panel_pin)),
            IndicatorPin::Unpinned(_) | IndicatorPin::Unpinnable => {
                HoverTarget::Node(NodeKey::Row(key))
            }
        }
    }

    pub fn menu_row(
        &self,
        key: IndicatorKey,
        config: &'model Config,
        node_states: &NodeStates,
        row_layout: MenuRowLayout,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let topic = family_topic(key.group.family);
        let emphasis = match node_states.opening(&NodeKey::Row(key.clone())) {
            NodeOpening::Opened => MenuRowEmphasis::Selected,
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        };
        let icon_size_px = config.theme.font.icon_size_px;
        let watch = node_states.watch_of(&key, self.default_watch());
        let alert = self.alert(config, clock);
        let alert_lines = alert.declared.alert_lines(&alert.name, key.clone(), watch);
        let alert_bell = (!alert_lines.is_empty()).then(|| {
            bell_toggle(
                GroupMenuPin::Item(key.clone()),
                watch,
                emphasis,
                icon_size_px,
            )
        });
        let indicator_pins = match node_states.row_pin(topic, key.clone(), self.pinning(config)) {
            IndicatorPin::Unpinnable => Vec::new(),
            IndicatorPin::Pinned(PanelPin {
                entry,
                duration: PanelPinDuration::Permanent,
                ..
            }) => vec![pin_toggle(entry, PinState::Pinned, emphasis, icon_size_px)],
            IndicatorPin::Pinned(PanelPin {
                duration: PanelPinDuration::ForcedByConfig { .. },
                ..
            }) => vec![
                IconGlyph::from(Phosphor::LockSimple(Weight::Fill))
                    .view(icon_size_px, emphasis.text_color()),
            ],
            IndicatorPin::Unpinned(entry) => {
                vec![pin_toggle(
                    entry,
                    PinState::Unpinned,
                    emphasis,
                    icon_size_px,
                )]
            }
        };
        let face = self.face(config, clock);
        let value = match self.value_view(config, ValuePlace::MenuRow, clock) {
            ValueView::Shown(value) | ValueView::Whole(value) => value,
            ValueView::Empty => Space::new().into(),
        };
        let row_name = face.name.clone().into_owned();
        let content = MenuRowContent::new(row_name)
            .icon(move |engagement| {
                let engaged_face = IndicatorFace {
                    status_look: face.status_look.engaged_as(engagement),
                    ..face.clone()
                };
                face_icon(config, &engaged_face).unwrap_or_else(|| Space::new().into())
            })
            .value(self.switched(config, value))
            .trailing(alert_bell.into_iter().chain(indicator_pins));
        let menu_row = menu_row_pressed_by(
            MenuRow::new(content).on_enter(menu_event(GroupMenuMessage::InspectRow {
                menu: topic,
                indicator: key,
            })),
            &self.gestures(config),
        );
        let menu_row = match self.scroll(config) {
            RowScroll::AdjustsValue(adjust_by_scroll) => {
                menu_row.on_scroll(move |delta| GroupEvent::Interaction(adjust_by_scroll(delta)))
            }
            RowScroll::Inert => menu_row,
        };
        menu_row.view(row_layout, menu_metrics(config))
    }

    pub fn handle_view(
        &self,
        group_icon: &NodeIcon,
        look: StatusLook,
        config: &'model Config,
        reveal_fraction: f32,
        engagement: Engagement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let icon = group_icon.placed_view(config, look, IconPlace::Handle(engagement));
        let hidden = 1.0 - reveal_fraction;
        let collapsing_value: Element<'model, GroupEvent> =
            match self.value_view(config, ValuePlace::Handle(engagement), clock) {
                ValueView::Shown(value) if hidden > 0.0 => reveal(
                    container(value).padding(Padding::ZERO.left(config.theme.spacing.item_gap)),
                    hidden,
                    Axis::Horizontal,
                )
                .into(),
                ValueView::Shown(_) | ValueView::Whole(_) | ValueView::Empty => Row::new().into(),
            };
        Row::with_children([
            badged(
                config,
                icon,
                self.badge(config, clock),
                look.engaged_as(engagement),
            ),
            collapsing_value,
        ])
        .align_y(Alignment::Center)
        .into()
    }
}
