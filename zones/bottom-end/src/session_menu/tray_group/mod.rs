use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::{
    group_indicators::{
        app_window_focus::AppWindowFocus,
        indicator_controls::IndicatorPinning,
        node_tree::{
            ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
            IndicatorNode, KeyedChildEvent, KeyedGroupMessage, ListedIndicator, NodeAction,
            NodeGestures, NodeStateMessage, group_state_changed, indicator_state_changed,
            panel_node::PanelNode, replace_indicators,
        },
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{clock::Clock, layer_surfaces::ActivationTokenOutcome},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    icon_catalog::drawable_icon_catalog::DrawableIconSources,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::tray_indicators::TrayItemKey,
    menu_handles::menu_group_keys::SessionGroupKey,
};
use sottomano_system_commands::desktop_windows_apps::status_notifier_tray_activation::TrayCommand;
use sottomano_system_readings::desktop_windows_apps::{
    application_menu_nodes::MenuItemId,
    status_notifier_tray::{TrayItemsSource, TrayUpdate},
    window_edge_placement::Placement,
};
use sottomano_toml_config::{Config, panel_menus::session_menu::tray::TrayConfig};

use self::tray_item::{TrayItemIndicator, TrayItemMessage};
use crate::session_menu::{SessionInput, SessionMenu, menu_routing::SessionMenuMessage};

mod tray_host_commands;
mod tray_item;
pub mod tray_items;

#[derive(Clone, Copy)]
pub struct TrayInput<'parent> {
    pub items: &'parent LatestSourceValue<TrayItemsSource>,
    pub icon_sources: DrawableIconSources<'parent>,
    pub window_placement: &'parent Placement,
    pub tray_config: &'parent TrayConfig,
}

#[derive(Default)]
pub struct TrayGroup {
    pub indicators: BTreeMap<TrayItemKey, Box<dyn IndicatorNode<TrayGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum TrayMessage {
    Update(TrayUpdate),
    Indicator(KeyedChildEvent<TrayItemKey, TrayItemMessage>),
    Send {
        command: TrayCommand,
        token: ActivationTokenOutcome,
    },
    MenuItemClicked {
        address: String,
        menu_path: String,
        id: MenuItemId,
    },
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<TrayItemKey, TrayItemMessage>> for TrayMessage {
    fn from(event: KeyedChildEvent<TrayItemKey, TrayItemMessage>) -> Self {
        TrayMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for TrayMessage {
    fn from(message: NodeStateMessage) -> Self {
        TrayMessage::State(message)
    }
}

impl Index<TrayItemKey> for TrayGroup {
    type Output = dyn IndicatorNode<TrayGroup>;

    fn index(&self, key: TrayItemKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for TrayGroup {
    type ChildKey = TrayItemKey;
    type Child = dyn IndicatorNode<TrayGroup>;
    type ChildMessage = TrayItemMessage;
    type ChildInput<'parent> = TrayInput<'parent>;
    type Message = TrayMessage;

    fn child_keys(&self) -> impl Iterator<Item = TrayItemKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for TrayGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Tray.title())
    }
}

impl TrayGroup {
    fn item_request(key: TrayItemKey, message: TrayItemMessage) -> NodeAction<TrayMessage> {
        NodeAction::Shell(match message {
            TrayItemMessage::Activate => {
                ShellRequest::SendTrayCommand(TrayCommand::Activate(key.address))
            }
            TrayItemMessage::Secondary => {
                ShellRequest::SendTrayCommand(TrayCommand::Secondary(key.address))
            }
            TrayItemMessage::FocusWindow(owner) => ShellRequest::FocusAppWindow(AppWindowFocus {
                owner,
                unmatched: TrayMessage::Indicator(KeyedChildEvent {
                    key,
                    event: ChildEvent::Node(TrayItemMessage::Activate),
                }),
            }),
        })
    }
}

impl GroupNode for TrayGroup {
    type Parent = SessionMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![ListedIndicator::discovered(
            TrayItemIndicator::discovered_glyph(),
            "Each tray item",
            TrayItemIndicator::listed_sections(),
        )]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: SessionInput<'node>) -> TrayInput<'node> {
        TrayInput {
            items: &input.tray.items,
            icon_sources: DrawableIconSources {
                icon_catalog: input.icon_catalog,
                pixmap_handles: &input.tray.pixmap_handles,
            },
            window_placement: input.window_placement,
            tray_config: input.tray_config,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::DotsThreeVertical(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: SessionInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn subscription(
        &self,
        _input: SessionInput<'_>,
        _config: &Config,
    ) -> Subscription<TrayMessage> {
        Subscription::none()
    }

    fn update(
        &mut self,
        group_key: &SessionGroupKey,
        message: TrayMessage,
        input: SessionInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TrayMessage> {
        match message {
            TrayMessage::Indicator(KeyedChildEvent { key, event }) => match event {
                ChildEvent::Node(message) => Self::item_request(key, message),
                ChildEvent::State(message) => indicator_state_changed(
                    &mut self.indicators,
                    key,
                    message,
                    group_key,
                    &self.state,
                ),
            },
            TrayMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
            TrayMessage::Update(TrayUpdate::Items(_)) => {
                self.parent_reading_changed(group_key, input, config, clock)
            }
            TrayMessage::Update(_)
            | TrayMessage::Send { .. }
            | TrayMessage::MenuItemClicked { .. } => NodeAction::None,
        }
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &SessionGroupKey,
        input: SessionInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TrayMessage> {
        let items = input
            .tray
            .items
            .get()
            .into_iter()
            .flatten()
            .map(|item| {
                let mut indicator = TrayItemIndicator::from(item.clone());
                indicator.state_mut().indicator_mut().pinning = IndicatorPinning::Unpinnable;
                (TrayItemKey::from(item), indicator)
            })
            .collect();
        replace_indicators(&mut self.indicators, items, group_key, &self.state);
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<SessionGroupKey, TrayMessage>> for SessionMenuMessage {
    fn from(keyed: KeyedGroupMessage<SessionGroupKey, TrayMessage>) -> Self {
        SessionMenuMessage::Tray(keyed.message)
    }
}

impl TryFrom<SessionMenuMessage> for TrayMessage {
    type Error = SessionMenuMessage;

    fn try_from(message: SessionMenuMessage) -> Result<Self, SessionMenuMessage> {
        match message {
            SessionMenuMessage::Tray(message) => Ok(message),
            other => Err(other),
        }
    }
}
