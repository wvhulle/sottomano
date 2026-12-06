use std::rc::Rc;

use corredo::popovers::{MenuRow, MenuRowContent, MenuRowEmphasis};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        CardHeader, HoverTarget,
        hover_card_body::hover_card_source_delivery::{HoverCard, SectionSource},
    },
    indicator_group_identity::{IndicatorGroupIdentity, IndicatorGroupTitle},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{GroupIndicator, IndicatorPinning, RowScroll};
use crate::{
    group_indicators::{
        indicator_gestures::menu_row_pressed_by,
        indicator_group_content::GroupEvent,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement,
            source_node::SourceNode,
        },
    },
    group_menus::{
        group_menu_state::{
            GroupMenuMessage, GroupMenuState, IndicatorPin, PanelPin, PanelPinDuration,
            family_topic,
        },
        group_menu_view::menu_event,
        menu_rows::group_menu_entries::{PinState, pin_toggle},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

impl<'view> GroupIndicator<'view> {
    #[must_use]
    pub fn node_liveness(
        &self,
        group: &IndicatorGroupIdentity,
        node_states: &GroupMenuState,
    ) -> Liveness {
        match self.pinning {
            IndicatorPinning::ForcedByConfig { .. } => Liveness::Pinned,
            IndicatorPinning::Pinnable | IndicatorPinning::Unpinnable => {
                node_states.liveness(&NodeKey::Row(self.indicator_key(group)))
            }
        }
    }

    #[must_use]
    pub fn node_source(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        (self.row_sources)(config)
    }

    #[must_use]
    pub fn section_nodes(
        &self,
        owner: &NodeKey,
        liveness: Liveness,
        config: &'view Config,
        clock: Clock,
    ) -> Vec<BoxedNode<'view>> {
        (self.card)(clock)
            .into_iter()
            .filter_map(|section| match section.source {
                SectionSource::Snapshot { source_name, .. } => Some(source_name),
                SectionSource::Local => None,
            })
            .map(|source_name| {
                let section_sources = Rc::clone(&self.section_sources);
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(owner.clone()),
                        source: source_name,
                    },
                    liveness,
                    subscribe: move || section_sources(source_name, config),
                }) as BoxedNode<'view>
            })
            .collect()
    }

    #[must_use]
    pub fn node_alerts(
        &self,
        group: &IndicatorGroupIdentity,
        config: &Config,
        clock: Clock,
    ) -> NodeAlerts {
        NodeAlerts {
            severity: self.alert_severity(),
            toasts: self.toast_requests(
                group,
                IndicatorGroupInteraction::expand_group(group.clone()),
                config.calendar.locale,
                clock,
            ),
            lines: self.alert_lines(),
        }
    }

    #[must_use]
    pub fn node_hover_card(
        &self,
        group: &IndicatorGroupIdentity,
        group_title: &IndicatorGroupTitle,
        node_states: &GroupMenuState,
        section_nodes: &[BoxedNode<'view>],
        clock: Clock,
    ) -> Option<HoverCard> {
        let header = match node_states.indicator_pin(family_topic(group.family), group, self) {
            IndicatorPin::Pinned(panel_pin) => CardHeader::Pinned {
                group_title: group_title.clone(),
                pin: Box::new(panel_pin),
            },
            IndicatorPin::Unpinned(_) | IndicatorPin::Unpinnable => CardHeader::Unheaded,
        };
        HoverCard::new(
            (self.card)(clock).into_iter().chain(
                section_nodes
                    .iter()
                    .filter_map(|section_node| section_node.hover_card(clock))
                    .flat_map(|section_card| section_card.sections),
            ),
            self.press_actions(),
            self.alert_lines(),
            header,
        )
    }

    pub fn node_view(
        self,
        group: &IndicatorGroupIdentity,
        config: &'view Config,
        node_states: &GroupMenuState,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'view, GroupEvent> {
        let topic = family_topic(group.family);
        let indicator_key = self.indicator_key(group);
        let indicator_pin = node_states.indicator_pin(topic, group, &self);
        let row_layout = match placement {
            NodePlacement::OnPanel(panel_position) => {
                let hover_target = match indicator_pin {
                    IndicatorPin::Pinned(panel_pin) => {
                        HoverTarget::PinnedOnPanel(Box::new(panel_pin))
                    }
                    IndicatorPin::Unpinned(_) | IndicatorPin::Unpinnable => {
                        HoverTarget::Node(NodeKey::Row(indicator_key))
                    }
                };
                return self.view(config, clock, hover_target, panel_position);
            }
            NodePlacement::InMenu(row_layout) => row_layout,
        };
        let emphasis = match node_states.opening(&NodeKey::Row(indicator_key.clone())) {
            NodeOpening::Opened => MenuRowEmphasis::Selected,
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        };
        let icon_size_px = config.theme.font.icon_size_px;
        let alert_bell = (!self.alert_lines().is_empty()).then(|| {
            IconGlyph::from(Phosphor::Bell(Weight::Regular))
                .view(icon_size_px, emphasis.text_color())
        });
        let indicator_pins = match indicator_pin {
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
        let content = MenuRowContent::new(self.indicator_name().into_owned())
            .icon(self.menu_icon(config))
            .value(self.menu_row_value(config, clock))
            .trailing(alert_bell.into_iter().chain(indicator_pins));
        let row = menu_row_pressed_by(
            MenuRow::new(content).on_enter(menu_event(GroupMenuMessage::InspectRow {
                menu: topic,
                indicator: indicator_key,
            })),
            &self.gestures,
        );
        let row = match self.row_scroll() {
            RowScroll::AdjustsValue(adjust_by_scroll) => {
                row.on_scroll(move |delta| GroupEvent::Interaction(adjust_by_scroll(delta)))
            }
            RowScroll::Inert => row,
        };
        row.view(row_layout, menu_metrics(config))
    }
}
