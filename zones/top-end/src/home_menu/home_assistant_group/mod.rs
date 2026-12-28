use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, Liveness, MenuGroup, NodeAction, NodeGestures,
    NodeStateMessage, NodeValue, Presence, panel_node::PanelNode, settle_discovered_groups,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    menu_handles::menu_group_keys::HomeGroupKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::home_assistant_entities::LabelledHomeSource;
use sottomano_toml_config::Config;

use self::server_setup_card::server_card;
pub use self::{
    area_group::{AreaGroup, AreaInput, AreaMessage},
    server_setup_card::SetupGap,
};
use super::{HomeInput, HomeMenu, menu_routing::HomeMenuMessage};

pub(crate) mod area_group;
mod entity_glyphs;
mod entity_level_slider;
mod entity_presses;
mod entity_row;
mod server_setup_card;

#[must_use]
pub fn server_glyph() -> IconGlyph {
    Phosphor::House(Weight::Regular).into()
}

#[must_use]
pub fn server_status_look(home: &LatestSourceValue<LabelledHomeSource>) -> StatusLook {
    match home.get() {
        Some(_) => StatusLook::default(),
        None => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
    }
}

impl HomeMenu {
    pub(super) fn reconcile_areas(&mut self) -> Vec<HomeGroupKey> {
        let Some(home) = self.home.get() else {
            return Vec::new();
        };
        let discovered = home.areas.iter().map(|area| {
            (
                HomeGroupKey::Area(area.placement.clone()),
                move || -> Box<dyn MenuGroup<HomeMenu>> {
                    Box::new(AreaGroup::from(&area.placement))
                },
            )
        });
        settle_discovered_groups(
            &mut self.groups,
            |key| matches!(key, HomeGroupKey::Area(_)),
            discovered,
        )
    }
}

pub struct HomeServerGroup {
    pub indicators: BTreeMap<Infallible, Box<dyn IndicatorNode<HomeServerGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum HomeServerMessage {
    Indicator(KeyedChildEvent<Infallible, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<Infallible, Infallible>> for HomeServerMessage {
    fn from(event: KeyedChildEvent<Infallible, Infallible>) -> Self {
        HomeServerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for HomeServerMessage {
    fn from(message: NodeStateMessage) -> Self {
        HomeServerMessage::State(message)
    }
}

impl From<KeyedGroupMessage<HomeGroupKey, HomeServerMessage>> for HomeMenuMessage {
    fn from(keyed: KeyedGroupMessage<HomeGroupKey, HomeServerMessage>) -> Self {
        HomeMenuMessage::Server(keyed.message)
    }
}

impl TryFrom<HomeMenuMessage> for HomeServerMessage {
    type Error = HomeMenuMessage;

    fn try_from(message: HomeMenuMessage) -> Result<Self, HomeMenuMessage> {
        match message {
            HomeMenuMessage::Server(message) => Ok(message),
            other => Err(other),
        }
    }
}

impl Default for HomeServerGroup {
    fn default() -> Self {
        Self {
            indicators: BTreeMap::new(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::HomeAssistant)),
        }
    }
}

impl Index<Infallible> for HomeServerGroup {
    type Output = dyn IndicatorNode<HomeServerGroup>;

    fn index(&self, key: Infallible) -> &Self::Output {
        match key {}
    }
}

impl Display for HomeServerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::HomeAssistant.title())
    }
}

impl PanelNode for HomeServerGroup {
    type ChildKey = Infallible;
    type Child = dyn IndicatorNode<HomeServerGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = HomeInput<'parent>;
    type Message = HomeServerMessage;

    fn child_keys(&self) -> impl Iterator<Item = Infallible> {
        self.indicators.keys().copied()
    }
}

impl GroupNode for HomeServerGroup {
    type Parent = HomeMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, input: HomeInput<'_>) -> Presence {
        match input.home.get() {
            Some(home) if !home.areas.is_empty() => Presence::Unlisted,
            Some(_) | None => Presence::Listed,
        }
    }

    fn child_input<'node>(&'node self, input: HomeInput<'node>) -> HomeInput<'node> {
        input
    }

    fn headline<'node>(
        &'node self,
        input: HomeInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let icon_size = config.theme.font.icon_size_px;
        let status_look = server_status_look(input.home);
        let value = match input.login(config) {
            Err(_) => panel_text(&config.theme.font, "not set up").into(),
            Ok(_) => NodeValue::from(input.home).view(config, |home| {
                let area_count = home.areas.len();
                panel_text(
                    &config.theme.font,
                    format!(
                        "{area_count} {}",
                        if area_count == 1 { "area" } else { "areas" }
                    ),
                )
                .into()
            }),
        };
        GroupHeadline {
            title: self.to_string(),
            icon: status_glyph(server_glyph(), status_look, icon_size),
            value: HeadlineValue::Shown(value),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: HomeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        CardOffer::Card(server_card(input, config, clock))
    }

    fn update(
        &mut self,
        message: HomeServerMessage,
        _input: HomeInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<HomeServerMessage> {
        match message {
            HomeServerMessage::Indicator(keyed) => match keyed.key {},
            HomeServerMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn parent_reading_liveness(&self) -> Liveness {
        self.state.liveness()
    }

    fn subscription(
        &self,
        _input: HomeInput<'_>,
        _config: &Config,
    ) -> Subscription<HomeServerMessage> {
        Subscription::none()
    }
}
