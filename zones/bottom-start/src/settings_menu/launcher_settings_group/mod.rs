use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Task};
use sottomano_panel_nodes::{
    group_indicators::{
        node_tree::{
            CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
            HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures,
            NodeStateMessage, panel_node::PanelNode,
        },
        toggle_control::{SwitchPosition, SwitchPresses},
    },
    setting_indicators::{
        SettingMessage,
        setting_switch::{SettingSwitch, SwitchReading},
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::logged_failure_task, clock::Clock, sqlite_singleton_flag,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::launcher_setting_indicators::LauncherIndicatorKey,
};
use sottomano_toml_config::Config;

use self::launcher_options::{CategoryAppOrder, OpenAppListing};

pub mod launcher_options;

#[derive(Debug, Clone)]
pub enum LauncherSettingsMessage {
    HideOpenAppsLoaded(OpenAppListing),
    SortByUsageLoaded(CategoryAppOrder),
    Indicator(KeyedChildEvent<LauncherIndicatorKey, SettingMessage>),
    State(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct LauncherOptions {
    pub open_app_listing: OpenAppListing,
    pub category_app_order: CategoryAppOrder,
}

pub struct LauncherSettingsGroup {
    pub options: LauncherOptions,
    pub indicators: ChildNodes<LauncherSettingsGroup>,
    pub state: GroupState,
}

impl Default for LauncherSettingsGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(
            IndicatorGroupFamily::LauncherSettings,
        ));
        let indicators = ChildNodes::default()
            .quiet(
                &state,
                LauncherIndicatorKey::HideOpenApps,
                SettingSwitch::<LauncherSettingsGroup>::new(
                    LauncherIndicatorKey::HideOpenApps.title(),
                    |_position| Phosphor::EyeSlash(Weight::Regular),
                    SwitchPresses {
                        turning_on: "leave out frequent apps with a window on this workspace",
                        turning_off: "list frequent apps even with a window on this workspace",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.open_app_listing)),
                ),
            )
            .quiet(
                &state,
                LauncherIndicatorKey::SortByUsage,
                SettingSwitch::<LauncherSettingsGroup>::new(
                    LauncherIndicatorKey::SortByUsage.title(),
                    |_position| Phosphor::SortAscending(Weight::Regular),
                    SwitchPresses {
                        turning_on: "list the most launched apps first in each category",
                        turning_off: "list the apps in each category alphabetically",
                    },
                    |input| SwitchReading::from(SwitchPosition::from(input.category_app_order)),
                ),
            );
        Self {
            options: LauncherOptions {
                open_app_listing: OpenAppListing::Listed,
                category_app_order: CategoryAppOrder::Alphabetical,
            },
            indicators,
            state,
        }
    }
}

impl From<KeyedChildEvent<LauncherIndicatorKey, SettingMessage>> for LauncherSettingsMessage {
    fn from(event: KeyedChildEvent<LauncherIndicatorKey, SettingMessage>) -> Self {
        LauncherSettingsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for LauncherSettingsMessage {
    fn from(message: NodeStateMessage) -> Self {
        LauncherSettingsMessage::State(message)
    }
}

impl Index<LauncherIndicatorKey> for LauncherSettingsGroup {
    type Output = dyn IndicatorNode<LauncherSettingsGroup>;

    fn index(&self, key: LauncherIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for LauncherSettingsGroup {
    type ChildKey = LauncherIndicatorKey;
    type Child = dyn IndicatorNode<LauncherSettingsGroup>;
    type ChildMessage = SettingMessage;
    type ChildInput<'parent> = LauncherOptions;
    type Message = LauncherSettingsMessage;

    fn child_keys(&self) -> impl Iterator<Item = LauncherIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for LauncherSettingsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::LauncherSettings.title())
    }
}

impl LauncherSettingsGroup {
    pub fn load() -> Task<LauncherSettingsMessage> {
        Task::batch([
            Task::perform(
                sqlite_singleton_flag::load(OpenAppListing::Listed),
                LauncherSettingsMessage::HideOpenAppsLoaded,
            ),
            Task::perform(
                sqlite_singleton_flag::load(CategoryAppOrder::Alphabetical),
                LauncherSettingsMessage::SortByUsageLoaded,
            ),
        ])
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, LauncherSettingsMessage>> {
        self.indicators
            .menu_rows(self.options, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, LauncherSettingsMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::SquaresFour(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            self.options,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.options, config, clock)
    }

    fn toggle(&mut self, key: LauncherIndicatorKey) -> NodeAction<LauncherSettingsMessage> {
        let options = &mut self.options;
        let label = "singleton flag: save".to_owned();
        NodeAction::Run(match key {
            LauncherIndicatorKey::HideOpenApps => {
                options.open_app_listing = options.open_app_listing.toggled();
                logged_failure_task(label, sqlite_singleton_flag::save(options.open_app_listing))
            }
            LauncherIndicatorKey::SortByUsage => {
                options.category_app_order = options.category_app_order.toggled();
                logged_failure_task(
                    label,
                    sqlite_singleton_flag::save(options.category_app_order),
                )
            }
        })
    }

    pub fn update(
        &mut self,
        message: LauncherSettingsMessage,
    ) -> NodeAction<LauncherSettingsMessage> {
        match message {
            LauncherSettingsMessage::HideOpenAppsLoaded(open_app_listing) => {
                self.options.open_app_listing = open_app_listing;
                NodeAction::None
            }
            LauncherSettingsMessage::SortByUsageLoaded(category_app_order) => {
                self.options.category_app_order = category_app_order;
                NodeAction::None
            }
            LauncherSettingsMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(SettingMessage::Pressed) => self.toggle(key),
                ChildEvent::Node(SettingMessage::ResetToTheme | SettingMessage::Controlled(_)) => {
                    NodeAction::None
                }
                ChildEvent::State(message) => {
                    self.indicators
                        .child_state_changed(key, message, &self.state)
                }
            },
            LauncherSettingsMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
