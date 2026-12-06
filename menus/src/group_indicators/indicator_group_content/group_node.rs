use corredo::{
    popovers::{
        CascadeDirection, IconColumn, MenuEntry, MenuRow, MenuRowEmphasis, MenuRowLayout,
        MenuSubmenu, PanelSubmenus, submenu_header_emphasis,
    },
    transitions::ExpansionState,
};
use iced::{Element, Subscription, widget::Row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader, HoverTarget, IndicatorKey, PanelPinOrigin,
        hover_card_body::hover_card_source_delivery::HoverCard,
    },
    icon_catalog::window_icons::WindowAssets,
    indicator_group_identity::IndicatorGroupIdentity,
    shell_theme::{menu_row_metrics::menu_metrics, shell_layer_appearance::LayerAppearance},
};
use sottomano_toml_config::Config;

use super::{GroupEvent, IndicatorGroupContent};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        panel_node::{
            NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode, card_node::card_view,
            row_node::RowNode, section_node::section_source,
        },
    },
    group_menus::{
        group_menu_state::{GroupMenuPin, GroupMenuState, GroupMenuTopic, PanelItems},
        menu_rows::group_menu_entries::{PinState, group_header},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub struct GroupNode<'model> {
    content: IndicatorGroupContent<'model>,
    topic: GroupMenuTopic,
    config: &'model Config,
    group_menus: &'model GroupMenuState,
    assets: WindowAssets<'model>,
    card_appearance: LayerAppearance,
}

impl<'model> GroupNode<'model> {
    #[must_use]
    pub fn new(
        content: IndicatorGroupContent<'model>,
        topic: GroupMenuTopic,
        config: &'model Config,
        group_menus: &'model GroupMenuState,
        assets: WindowAssets<'model>,
        card_appearance: LayerAppearance,
    ) -> Self {
        Self {
            content,
            topic,
            config,
            group_menus,
            assets,
            card_appearance,
        }
    }

    #[must_use]
    pub fn identity(&self) -> &IndicatorGroupIdentity {
        &self.content.group_identity
    }

    fn pin_state(&self) -> PinState {
        match self.panel_pin() {
            PanelPinOrigin::Pinned(_) => PinState::Pinned,
            PanelPinOrigin::Unpinned => PinState::Unpinned,
        }
    }

    pub(crate) fn panel_pin(&self) -> PanelPinOrigin {
        self.group_menus.panel_pin(
            self.topic,
            GroupMenuPin::Group(self.content.group_identity.clone()),
        )
    }

    pub(crate) fn rows(&self) -> Vec<RowNode<'model>> {
        self.row_nodes(self.content.group_rows())
    }

    fn row_nodes(&self, group_rows: Vec<GroupIndicator<'model>>) -> Vec<RowNode<'model>> {
        let expand = self.content.expand_interaction();
        group_rows
            .into_iter()
            .map(|indicator| RowNode {
                group: self.content.group_identity.clone(),
                indicator,
                group_row_sources: self.content.shared_row_sources(),
                expand: expand.clone(),
                topic: self.topic,
                config: self.config,
                group_menus: self.group_menus,
                assets: self.assets,
                card_appearance: self.card_appearance,
            })
            .collect()
    }

    pub fn with_hovered_indicator<Read>(
        &self,
        target: &HoverTarget,
        read: impl FnOnce(&GroupIndicator<'model>) -> Read,
    ) -> Option<Read> {
        self.content.with_hovered_indicator(target, read)
    }

    #[must_use]
    fn expansion_state(&self) -> ExpansionState {
        self.group_menus.expansions.state_of(self.identity())
    }

    pub fn hover_card(&self, target: &HoverTarget, clock: Clock) -> Option<HoverCard> {
        self.content
            .hover_card(target, self.expansion_state(), clock)
    }

    #[must_use]
    pub fn hovered_row(&self, target: &HoverTarget) -> Option<RowNode<'model>> {
        let indicator_key = target.indicator_key()?;
        self.row_with_key(indicator_key)
    }

    fn row_with_key(&self, indicator_key: &IndicatorKey) -> Option<RowNode<'model>> {
        if indicator_key.group != self.content.group_identity {
            return None;
        }
        self.rows()
            .into_iter()
            .find(|row| row.indicator().indicator_name() == indicator_key.name)
    }

    pub(crate) fn menu_entry(
        self,
        direction: CascadeDirection,
        clock: Clock,
    ) -> MenuEntry<'model, NodeKey, GroupEvent> {
        let opening = self.opening(self.group_menus);
        let rows = match opening {
            NodeOpening::Opened => self.rows(),
            NodeOpening::Closed => Vec::new(),
        };
        let header_emphasis = match self.group_menus.opening(&self.key()) {
            NodeOpening::Opened if rows.is_empty() => MenuRowEmphasis::Unavailable,
            NodeOpening::Opened => submenu_header_emphasis(
                self.group_menus.presentation.layout,
                ExpansionState::Expanded,
            ),
            NodeOpening::Closed => MenuRowEmphasis::Plain,
        };
        let header_layout =
            MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Present);
        let config = self.config;
        let pin_state = self.pin_state();
        let IndicatorGroupContent {
            group_identity,
            group_title,
            headline_indicator,
            ..
        } = self.content;
        let header = MenuRow::new(group_header(
            &group_title,
            &headline_indicator,
            &group_identity,
            config,
            clock,
            header_emphasis,
            pin_state,
        ))
        .view(header_layout, menu_metrics(config));
        match opening {
            NodeOpening::Closed => {
                MenuSubmenu::unopened(NodeKey::Group(group_identity), header).into()
            }
            NodeOpening::Opened => {
                let row_layout =
                    MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Absent);
                let entries: Vec<MenuEntry<'model, NodeKey, GroupEvent>> = rows
                    .into_iter()
                    .map(|row| row.menu_item(row_layout, clock).into())
                    .collect();
                MenuSubmenu::new(NodeKey::Group(group_identity), header, entries).into()
            }
        }
    }
}

impl<'model> PanelNode<'model> for GroupNode<'model> {
    type Child = RowNode<'model>;

    fn key(&self) -> NodeKey {
        NodeKey::Group(self.content.group_identity.clone())
    }

    fn sources(&self, clock: Clock) -> Subscription<PanelMenusMessage> {
        let headline_card_sources = match self.group_menus.hovered_headline(self.identity()) {
            NodeOpening::Opened => {
                let headline = &self.content.headline_indicator;
                Subscription::batch((headline.card)(clock).iter().map(|section| {
                    section_source(&section.source, &headline.section_sources, self.config)
                }))
            }
            NodeOpening::Closed => Subscription::none(),
        };
        Subscription::batch([
            self.content.own_sources(self.config),
            (self.content.headline_indicator.row_sources)(self.config),
            headline_card_sources,
        ])
    }

    fn alerts(&self, _clock: Clock) -> NodeAlerts {
        NodeAlerts {
            severity: self.content.headline_indicator.alert_severity(),
            ..NodeAlerts::default()
        }
    }

    fn children(&self, _clock: Clock) -> Vec<RowNode<'model>> {
        self.rows()
    }

    fn view(self, placement: NodePlacement, clock: Clock) -> Element<'model, GroupEvent> {
        match placement {
            NodePlacement::OnPanel(panel_position) => {
                if let PanelPinOrigin::Pinned(_) = self.panel_pin() {
                    let group_rows = self.content.group_rows();
                    let topic = self.topic;
                    let expansion_state = self.expansion_state();
                    return self.content.pinned_from(topic).view_events(
                        group_rows,
                        expansion_state,
                        self.config,
                        panel_position,
                        clock,
                    );
                }
                Row::with_children(
                    self.rows()
                        .into_iter()
                        .filter_map(|row| row.pinned_view(panel_position, clock)),
                )
                .spacing(self.config.theme.spacing.item_gap)
                .into()
            }
            NodePlacement::InMenu(row_layout) => MenuRow::new(group_header(
                &self.content.group_title,
                &self.content.headline_indicator,
                &self.content.group_identity,
                self.config,
                clock,
                MenuRowEmphasis::Plain,
                self.pin_state(),
            ))
            .view(row_layout, menu_metrics(self.config)),
            NodePlacement::Card => {
                let hover_card = self.content.headline_indicator.hover_card_with_gestures(
                    clock,
                    self.content.handle_actions(self.expansion_state()),
                    CardHeader::Unheaded,
                );
                card_view(
                    hover_card,
                    self.config,
                    self.assets,
                    self.card_appearance,
                    clock,
                )
            }
        }
    }

    fn opening(&self, group_menus: &GroupMenuState) -> NodeOpening {
        match group_menus.opening(&self.key()) {
            NodeOpening::Opened => NodeOpening::Opened,
            NodeOpening::Closed
                if group_menus.panel_items_of(self.identity()) == PanelItems::Present
                    || self.expansion_state() == ExpansionState::Expanded =>
            {
                NodeOpening::Opened
            }
            NodeOpening::Closed => NodeOpening::Closed,
        }
    }
}
