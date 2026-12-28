use std::{
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::caldav_indicators::CaldavIndicatorKey,
};
use sottomano_system_readings::{
    Source,
    caldav_tasks_events::{
        caldav_agenda::CaldavAccount,
        caldav_open_tasks::{OpenTaskList, OpenTaskListSource},
        caldav_server_provider::CaldavProvider,
        caldav_upcoming_events::{UpcomingEventList, UpcomingEventListSource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{
    Config, SecretPaths, panel_menus::agenda_menu::caldav_account::CaldavAccountConfig,
    secrets::StoredSecret,
};

use self::{open_tasks::OpenTasks, upcoming_events::UpcomingEvents};

mod open_tasks;
pub mod upcoming_events;

pub struct CaldavGroup {
    pub password: StoredSecret,
    pub events: LatestSourceValue<UpcomingEventListSource>,
    pub tasks: LatestSourceValue<OpenTaskListSource>,
    pub indicators: ChildNodes<CaldavGroup>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct CaldavInput<'parent> {
    pub events: &'parent LatestSourceValue<UpcomingEventListSource>,
    pub tasks: &'parent LatestSourceValue<OpenTaskListSource>,
    pub configured: Presence,
}

#[derive(Debug, Clone)]
pub enum CaldavMessage {
    UpcomingEvents(
        Box<Result<UpcomingEventList, <UpcomingEventListSource as Source>::SourceError>>,
    ),
    OpenTasks(Box<Result<OpenTaskList, <OpenTaskListSource as Source>::SourceError>>),
    Indicator(KeyedChildEvent<CaldavIndicatorKey, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<CaldavIndicatorKey, Infallible>> for CaldavMessage {
    fn from(event: KeyedChildEvent<CaldavIndicatorKey, Infallible>) -> Self {
        CaldavMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for CaldavMessage {
    fn from(message: NodeStateMessage) -> Self {
        CaldavMessage::State(message)
    }
}

impl Index<CaldavIndicatorKey> for CaldavGroup {
    type Output = dyn IndicatorNode<CaldavGroup>;

    fn index(&self, key: CaldavIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for CaldavGroup {
    type ChildKey = CaldavIndicatorKey;
    type Child = dyn IndicatorNode<CaldavGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = CaldavInput<'parent>;
    type Message = CaldavMessage;

    fn child_keys(&self) -> impl Iterator<Item = CaldavIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for CaldavGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Caldav.title())
    }
}

impl CaldavGroup {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Caldav));
        Self {
            system_bus: BusLink::Connecting,
            password: secrets.caldav_password.clone(),
            events: LatestSourceValue::keyed_by_secret(&secrets.caldav_password),
            tasks: LatestSourceValue::keyed_by_secret(&secrets.caldav_password),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    CaldavIndicatorKey::UpcomingEvents,
                    UpcomingEvents::default(),
                )
                .quiet(&state, CaldavIndicatorKey::OpenTasks, OpenTasks::default()),
            state,
        }
    }

    fn account(&self, config: &CaldavAccountConfig) -> Option<CaldavAccount> {
        let StoredSecret::Present(password) = &self.password else {
            return None;
        };
        Some(CaldavAccount {
            server_url: config.configured_server_url()?.to_owned(),
            user: config.configured_user()?.to_owned(),
            password: password.clone(),
            upcoming_days: config.upcoming_days,
            change_poll_interval: config.change_poll_interval,
            recheck_interval: config.recheck_interval,
        })
    }

    fn configured(&self, config: &Config) -> Presence {
        match self.account(&config.panel_menus.agenda.caldav) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn input(&self, config: &Config) -> CaldavInput<'_> {
        CaldavInput {
            events: &self.events,
            tasks: &self.tasks,
            configured: self.configured(config),
        }
    }

    fn provider_glyph(&self) -> IconGlyph {
        let provider = self
            .events
            .get()
            .map(|upcoming_events| &upcoming_events.provider)
            .or_else(|| self.tasks.get().map(|open_tasks| &open_tasks.provider));
        match provider {
            Some(CaldavProvider::Nextcloud(_)) => SimpleIcon::Nextcloud.into(),
            Some(CaldavProvider::Icloud) => SimpleIcon::iCloud.into(),
            Some(CaldavProvider::GoogleCalendar) => SimpleIcon::GoogleCalendar.into(),
            Some(CaldavProvider::Zoho) => SimpleIcon::Zoho.into(),
            Some(CaldavProvider::MailboxOrg) => SimpleIcon::mailbox.into(),
            Some(CaldavProvider::Unrecognised) | None => Phosphor::Notebook(Weight::Regular).into(),
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CaldavMessage>> {
        self.indicators
            .menu_rows(self.input(config), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, CaldavMessage> {
        let input = self.input(config);
        let icon = self
            .provider_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators
            .named_card(row, self.input(config), config, clock)
    }

    pub fn update(
        &mut self,
        message: CaldavMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CaldavMessage> {
        match message {
            CaldavMessage::UpcomingEvents(delivery) => {
                self.events.receive(*delivery, clock);
                let configured = self.configured(config);
                let input = CaldavInput {
                    events: &self.events,
                    tasks: &self.tasks,
                    configured,
                };
                self.indicators.reading_changed(
                    CaldavIndicatorKey::UpcomingEvents,
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            CaldavMessage::OpenTasks(delivery) => {
                self.tasks.receive(*delivery, clock);
                let configured = self.configured(config);
                let input = CaldavInput {
                    events: &self.events,
                    tasks: &self.tasks,
                    configured,
                };
                self.indicators.reading_changed(
                    CaldavIndicatorKey::OpenTasks,
                    input,
                    &self.state,
                    config,
                    clock,
                )
            }
            CaldavMessage::Indicator(KeyedChildEvent { key, event }) => {
                let configured = self.configured(config);
                let input = CaldavInput {
                    events: &self.events,
                    tasks: &self.tasks,
                    configured,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            CaldavMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<CaldavMessage> {
        let Some(account) = self.account(&config.panel_menus.agenda.caldav) else {
            return Subscription::none();
        };
        let events_feed = match self
            .indicators
            .liveness_among([CaldavIndicatorKey::UpcomingEvents], &self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(UpcomingEventListSource {
                        system_bus,
                        caldav_account: account.clone(),
                    })
                })
                .map(|delivery| CaldavMessage::UpcomingEvents(Box::new(delivery))),
        };
        let tasks_feed = match self
            .indicators
            .liveness_among([CaldavIndicatorKey::OpenTasks], &self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(OpenTaskListSource {
                        system_bus,
                        caldav_account: account,
                    })
                })
                .map(|delivery| CaldavMessage::OpenTasks(Box::new(delivery))),
        };
        Subscription::batch([events_feed, tasks_feed])
    }
}
