use std::borrow::Cow;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        CardHeader, IndicatorKey, PressAction,
        hover_card_body::{
            Section,
            hover_card_source_delivery::{AlertWatch, HoverCard},
        },
    },
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
};
use sottomano_toml_config::Config;

use super::{NodeAlerts, NodeKey};
use crate::{
    group_indicators::{
        group_events::{GroupEvent, HandleScrollForwarding},
        indicator_alert::IndicatorAlert,
        indicator_controls::{IndicatorPinning, IndicatorPowerControl, RowScroll},
        indicator_drawing::{IndicatorFace, NodeIcon, ReadoutBadge},
        indicator_gestures::RowGesture,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::indicator::{ValuePlace, ValueView},
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub enum NodeRefresh {
    Unrefreshable,
    Fetch(Task<PanelMenusMessage>),
    Interaction(IndicatorGroupInteraction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Listed,
    Unlisted,
}

pub trait DynPanelNode<'model> {
    fn name(&self) -> NodeName;

    fn icon(&self, config: &Config) -> NodeIcon;

    fn source(&self, config: &Config) -> Subscription<PanelMenusMessage>;

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>>;
}

pub trait DynSection<'model>: DynPanelNode<'model> {
    fn section(&self, clock: Clock) -> Section;
}

pub trait DynIndicator<'model>: DynPanelNode<'model> {
    fn presence(&self) -> Presence;

    fn alert(&self, config: &'model Config, clock: Clock) -> IndicatorAlert;

    fn face(&self, config: &'model Config, clock: Clock) -> IndicatorFace;

    fn value_view(
        &self,
        config: &'model Config,
        place: ValuePlace,
        clock: Clock,
    ) -> ValueView<'model, GroupEvent>;

    fn badge(&self, config: &'model Config, clock: Clock) -> ReadoutBadge;

    fn gestures(&self, config: &'model Config) -> Vec<RowGesture>;

    fn scroll(&self, config: &'model Config) -> RowScroll<'model>;

    fn power_control(&self, config: &'model Config) -> IndicatorPowerControl;

    fn press_actions(&self, config: &'model Config) -> Vec<PressAction>;

    fn pinning(&self, config: &Config) -> IndicatorPinning;

    fn refresh(&self, config: &Config) -> NodeRefresh;

    fn default_watch(&self) -> AlertWatch;

    fn alerts(
        &self,
        key: IndicatorKey,
        watch: AlertWatch,
        config: &'model Config,
        clock: Clock,
    ) -> NodeAlerts {
        let alert = self.alert(config, clock);
        NodeAlerts {
            severity: alert.declared.severity(alert.status_look),
            toasts: alert.declared.toast_requests(
                alert.name.clone(),
                alert.status_look,
                key.clone(),
                IndicatorGroupInteraction::expand_group(key.group.clone()),
                config.calendar.locale,
                clock,
            ),
            lines: alert.declared.alert_lines(&alert.name, key, watch),
        }
    }

    fn card(
        &self,
        gestures: Vec<PressAction>,
        header: CardHeader,
        key: IndicatorKey,
        watch: AlertWatch,
        config: &'model Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let alert = self.alert(config, clock);
        HoverCard::new(
            self.children(config, clock)
                .into_iter()
                .filter_map(|child| match child {
                    ErasedNode::Section(section) => Some(section.section(clock)),
                    ErasedNode::Group(_) | ErasedNode::Indicator(_) | ErasedNode::Source(_) => None,
                }),
            gestures,
            alert.declared.alert_lines(&alert.name, key, watch),
            header,
        )
    }
}

pub trait DynGroup<'model>: DynPanelNode<'model> {
    fn identity(&self) -> IndicatorGroupIdentity;

    fn headline(&self) -> Box<dyn DynIndicator<'model> + 'model>;

    fn scroll(&self) -> HandleScrollForwarding<'model>;
}

pub enum ErasedNode<'model> {
    Group(Box<dyn DynGroup<'model> + 'model>),
    Indicator(Box<dyn DynIndicator<'model> + 'model>),
    Section(Box<dyn DynSection<'model> + 'model>),
    Source(Box<dyn DynPanelNode<'model> + 'model>),
}

impl<'model> ErasedNode<'model> {
    #[must_use]
    pub fn key(&self, parent: &NodeKey) -> NodeKey {
        let name = Cow::from(&self.name());
        match self {
            ErasedNode::Group(group) => NodeKey::Group(group.identity()),
            ErasedNode::Indicator(_) => {
                let NodeKey::Group(group) = parent else {
                    return NodeKey::Section {
                        owner: Box::new(parent.clone()),
                        name,
                    };
                };
                NodeKey::Row(IndicatorKey {
                    group: group.clone(),
                    name,
                })
            }
            ErasedNode::Section(_) | ErasedNode::Source(_) => NodeKey::Section {
                owner: Box::new(parent.clone()),
                name,
            },
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        match self {
            ErasedNode::Group(group) => group.name(),
            ErasedNode::Indicator(indicator) => indicator.name(),
            ErasedNode::Section(section) => section.name(),
            ErasedNode::Source(source) => source.name(),
        }
    }

    pub fn source(&self, config: &Config) -> Subscription<PanelMenusMessage> {
        match self {
            ErasedNode::Group(group) => group.source(config),
            ErasedNode::Indicator(indicator) => indicator.source(config),
            ErasedNode::Section(section) => section.source(config),
            ErasedNode::Source(source) => source.source(config),
        }
    }

    #[must_use]
    pub fn children(&self, config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        match self {
            ErasedNode::Group(group) => group.children(config, clock),
            ErasedNode::Indicator(indicator) => indicator.children(config, clock),
            ErasedNode::Section(section) => section.children(config, clock),
            ErasedNode::Source(source) => source.children(config, clock),
        }
    }

    #[must_use]
    pub fn alerts(
        &self,
        key: &NodeKey,
        watch: AlertWatch,
        config: &'model Config,
        clock: Clock,
    ) -> NodeAlerts {
        match (self, key) {
            (ErasedNode::Indicator(indicator), NodeKey::Row(indicator_key))
                if indicator.presence() == Presence::Listed =>
            {
                indicator.alerts(indicator_key.clone(), watch, config, clock)
            }
            _ => NodeAlerts::default(),
        }
    }
}
