use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardedNode};
use sottomano_surfaces::{
    background_runtime::background_work::push_polled_subscription,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;
pub mod open_tasks;
pub mod upcoming_events;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
    NodeStateMessage, PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    caldav_tasks_events::{
        caldav_agenda::CaldavAccount, caldav_open_tasks::OpenTaskList,
        caldav_server_provider::CaldavProvider, caldav_upcoming_events::UpcomingEventList,
    },
    system_protocol_clients::dbus_desktop_buses::OnBus,
};
use sottomano_toml_config::{
    Config, SecretPaths, panel_menus::agenda_menu::caldav_account::CaldavAccountConfig,
    secrets::StoredSecret,
};

use self::{
    open_tasks::{OpenTasks, OpenTasksMessage},
    upcoming_events::{UpcomingEvents, UpcomingEventsMessage},
};

pub struct CaldavGroup {
    pub password: StoredSecret,
    pub upcoming_events: UpcomingEvents,
    pub open_tasks: OpenTasks,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum CaldavMessage {
    UpcomingEvents(UpcomingEventsMessage),
    OpenTasks(OpenTasksMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for CaldavMessage {
    fn from(message: NodeStateMessage) -> Self {
        CaldavMessage::State(message)
    }
}

impl CaldavGroup {
    #[must_use]
    pub fn new(secrets: &SecretPaths) -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Caldav))
        };
        let row_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..IndicatorState::from(state.row_key(&NodeName::fixed(name)))
        };
        Self {
            system_bus: BusLink::Connecting,
            password: secrets.caldav_password.clone(),
            upcoming_events: UpcomingEvents {
                events: LatestSourceValue::keyed_by_secret(&secrets.caldav_password),
                state: row_state(UpcomingEventList::NAME),
            },
            open_tasks: OpenTasks {
                tasks: LatestSourceValue::keyed_by_secret(&secrets.caldav_password),
                state: row_state(OpenTaskList::NAME),
            },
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
            push_safety_recheck_interval: config.push_safety_recheck_interval,
            subscription_download_interval: config.subscription_download_interval,
        })
    }

    fn configured(&self, config: &Config) -> Presence {
        match self.account(&config.panel_menus.agenda.caldav) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, CaldavMessage> {
        let provider = self
            .upcoming_events
            .events
            .get()
            .map(|upcoming_events| &upcoming_events.provider)
            .or_else(|| {
                self.open_tasks
                    .tasks
                    .get()
                    .map(|open_tasks| &open_tasks.provider)
            });
        let glyph: IconGlyph = match provider {
            Some(CaldavProvider::Nextcloud(_)) => SimpleIcon::Nextcloud.into(),
            Some(CaldavProvider::Icloud) => SimpleIcon::iCloud.into(),
            Some(CaldavProvider::GoogleCalendar) => SimpleIcon::GoogleCalendar.into(),
            Some(CaldavProvider::Zoho) => SimpleIcon::Zoho.into(),
            Some(CaldavProvider::MailboxOrg) => SimpleIcon::mailbox.into(),
            Some(CaldavProvider::Unrecognised) | None => Phosphor::Notebook(Weight::Regular).into(),
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, CaldavMessage>> {
        let place = DrawPlacement::MenuRow(layout);
        let configured = self.configured(config);
        [
            (self.upcoming_events.presence(configured) == Presence::Listed).then(|| {
                self.upcoming_events.state.menu_item(
                    self.upcoming_events
                        .view(config, clock, place, (), &self.state)
                        .map(CaldavMessage::UpcomingEvents),
                    &self.state,
                )
            }),
            (self.open_tasks.presence(configured) == Presence::Listed).then(|| {
                self.open_tasks.state.menu_item(
                    self.open_tasks
                        .view(config, clock, place, (), &self.state)
                        .map(CaldavMessage::OpenTasks),
                    &self.state,
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<CaldavMessage> {
        NodeAction::Batch(vec![
            self.upcoming_events
                .update(
                    UpcomingEventsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CaldavMessage::UpcomingEvents),
            self.open_tasks
                .update(
                    OpenTasksMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(CaldavMessage::OpenTasks),
        ])
    }
}

impl PanelNode for CaldavGroup {
    type Message = CaldavMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, CaldavMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => self.icon_view(config),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| PanelItem::new(self.icon_view(config)).group_view(&self.state, config))
                .into_iter()
                .chain(
                    [
                        (self.upcoming_events.state.effective_pin(&self.state) == PinState::Pinned
                            && self.upcoming_events.presence(self.configured(config))
                                == Presence::Listed)
                            .then(|| {
                                self.upcoming_events
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(CaldavMessage::UpcomingEvents)
                            }),
                        (self.open_tasks.state.effective_pin(&self.state) == PinState::Pinned
                            && self.open_tasks.presence(self.configured(config))
                                == Presence::Listed)
                            .then(|| {
                                self.open_tasks
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(CaldavMessage::OpenTasks)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: CaldavMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<CaldavMessage> {
        match message {
            CaldavMessage::UpcomingEvents(message) => self
                .upcoming_events
                .update(message, config, clock, &self.state)
                .map(CaldavMessage::UpcomingEvents),
            CaldavMessage::OpenTasks(message) => self
                .open_tasks
                .update(message, config, clock, &self.state)
                .map(CaldavMessage::OpenTasks),
            CaldavMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            CaldavMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<CaldavMessage> {
        let Some(account) = self.account(&config.panel_menus.agenda.caldav) else {
            return Subscription::none();
        };
        let events_feed = match self.upcoming_events.state.liveness(&self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    let subscription_key = account.clone();
                    let account = subscription_key.clone();
                    push_polled_subscription::<UpcomingEventList>(OnBus {
                        bus,
                        inputs: account,
                    })
                    .with(subscription_key)
                })
                .map(|(_account, delivery)| {
                    CaldavMessage::UpcomingEvents(UpcomingEventsMessage::Events(Box::new(delivery)))
                }),
        };
        let tasks_feed = match self.open_tasks.state.liveness(&self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => self
                .system_bus
                .subscription(|bus| {
                    let subscription_key = account;
                    let account = subscription_key.clone();
                    push_polled_subscription::<OpenTaskList>(OnBus {
                        bus,
                        inputs: account,
                    })
                    .with(subscription_key)
                })
                .map(|(_account, delivery)| {
                    CaldavMessage::OpenTasks(OpenTasksMessage::Tasks(Box::new(delivery)))
                }),
        };
        Subscription::batch([events_feed, tasks_feed])
    }
}

impl CaldavGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Caldav.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.upcoming_events.name() => {
                Some(
                    self.upcoming_events
                        .hover_card(config, clock, (), &self.state),
                )
            }
            name if *name == self.open_tasks.name() => {
                Some(self.open_tasks.hover_card(config, clock, (), &self.state))
            }
            _ => None,
        }
    }
}
