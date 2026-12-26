use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, NodeValue};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription, menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source, home_assistant_entities::LabelledHomeSource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod area_group;
mod entity_glyphs;
mod entity_level_slider;
mod entity_row;
mod server_setup_card;

use std::collections::BTreeMap;

use corredo::popovers::{MenuRow, MenuRowContent, MenuRowLayout};
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CascadeGroup, DrawPlacement, GroupState, Liveness, NodeAction, NodeStateMessage, PanelItem,
        PanelNode, PinState, RestoredStates,
    },
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    shell_theme::{
        engaged_looks::{glyph_looks, status_glyph},
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_commands::home_assistant_services::{EntityServiceCall, call_entity_service};
use sottomano_system_readings::home_assistant_entities::{
    AreaPlacement, HomeAssistantLogin, LabelledHome,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    area_group::{AreaGroup, AreaMessage},
    entity_row::EntityRowMessage,
    server_setup_card::SetupGap,
};

pub struct HomeAssistantGroup {
    pub access_token: StoredSecret,
    pub home: LatestSourceValue<LabelledHomeSource>,
    pub area_groups: BTreeMap<AreaPlacement, AreaGroup>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum HomeAssistantMessage {
    Home(Result<LabelledHome, <LabelledHomeSource as Source>::SourceError>),
    Area(AreaPlacement, AreaMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for HomeAssistantMessage {
    fn from(message: NodeStateMessage) -> Self {
        HomeAssistantMessage::State(message)
    }
}

fn server_glyph() -> IconGlyph {
    Phosphor::House(Weight::Regular).into()
}

impl HomeAssistantGroup {
    #[must_use]
    pub fn new(access_token: StoredSecret) -> Self {
        Self {
            home: LatestSourceValue::keyed_by_secret(&access_token),
            access_token,
            area_groups: BTreeMap::new(),
            restored: RestoredStates::default(),
            system_bus: BusLink::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::HomeAssistant)),
        }
    }

    pub fn login(&self, config: &Config) -> Result<HomeAssistantLogin, Vec<SetupGap>> {
        let server_config = &config.panel_menus.home.home_assistant;
        let server_url = server_config.configured_server_url();
        let setup_gaps: Vec<SetupGap> = [
            server_url.is_none().then_some(SetupGap::ServerUrlUnset),
            (self.access_token == StoredSecret::Absent).then_some(SetupGap::AccessTokenMissing),
        ]
        .into_iter()
        .flatten()
        .collect();
        let Some(server_url) = server_url else {
            return Err(setup_gaps);
        };
        let StoredSecret::Present(access_token) = &self.access_token else {
            return Err(setup_gaps);
        };
        Ok(HomeAssistantLogin {
            server_url: server_url.to_owned(),
            label: server_config.label.clone(),
            access_token: access_token.clone(),
        })
    }

    fn status_look(&self) -> StatusLook {
        match self.home.get() {
            Some(_) => StatusLook::default(),
            None => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, HomeAssistantMessage> {
        if self.login(config).is_err() {
            return panel_text(&config.theme.font, "not set up").into();
        }
        NodeValue::from(&self.home).view(config, |home| {
            let area_count = home.areas.len();
            panel_text(
                &config.theme.font,
                format!(
                    "{area_count} {}",
                    if area_count == 1 { "area" } else { "areas" }
                ),
            )
            .into()
        })
    }

    fn reconcile_areas(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeAssistantMessage> {
        let Some(home) = self.home.get() else {
            return NodeAction::None;
        };
        self.area_groups
            .retain(|placement, _| home.areas.iter().any(|area| area.placement == *placement));
        let restorations = home
            .areas
            .iter()
            .map(|area| {
                let placement = area.placement.clone();
                let restored = if let Some(area_group) = self.area_groups.get_mut(&placement) {
                    area_group.adopt(area.entities.clone(), &self.restored);
                    NodeAction::None
                } else {
                    let mut area_group = AreaGroup::new(&placement);
                    area_group.adopt(area.entities.clone(), &self.restored);
                    let restored = match &self.restored {
                        RestoredStates::Restored(stored) => area_group.update(
                            AreaMessage::State(NodeStateMessage::Restore(stored.clone())),
                            config,
                            clock,
                            (),
                        ),
                        RestoredStates::Unrestored => NodeAction::None,
                    };
                    self.area_groups.insert(placement.clone(), area_group);
                    restored
                };
                restored.map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            })
            .collect();
        NodeAction::Batch(restorations)
    }

    fn service_call(
        &self,
        config: &Config,
        placement: AreaPlacement,
        entity_id: String,
        service_call: EntityServiceCall,
    ) -> NodeAction<HomeAssistantMessage> {
        let Ok(login) = self.login(config) else {
            return NodeAction::None;
        };
        let call = call_entity_service(login, entity_id.clone(), service_call);
        match service_call {
            EntityServiceCall::SetLevel { value, .. } => NodeAction::Run(
                ControlMessage::commit("Home Assistant level", value, call).map(
                    move |control_message| {
                        HomeAssistantMessage::Area(
                            placement.clone(),
                            AreaMessage::Entity(
                                entity_id.clone(),
                                EntityRowMessage::Control(control_message),
                            ),
                        )
                    },
                ),
            ),
            EntityServiceCall::Toggle | EntityServiceCall::Trigger(_) => {
                logged_failure_task(format!("Home Assistant call on {entity_id}"), call).into()
            }
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, HomeAssistantMessage>> {
        if self.area_groups.is_empty() {
            return vec![CascadeGroup {
                key: self.state.key.clone(),
                group_row: self.view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                rows: Vec::new(),
            }];
        }
        self.area_groups
            .iter()
            .map(|(placement, area_group)| {
                let placement = placement.clone();
                CascadeGroup::with_rows_when_open(
                    area_group.state.key.clone(),
                    area_group.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.home,
                        (),
                    ),
                    open_submenus,
                    || area_group.rows_view(config, clock, layout, &self.home),
                )
                .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        if key.group == self.state.key {
            return Some(self.server_card(config, clock));
        }
        self.area_groups
            .values()
            .find(|area_group| area_group.state.key == key.group)
            .and_then(|area_group| {
                area_group.card(
                    config,
                    clock,
                    &NodeName::Named(key.name.clone()),
                    &self.home,
                )
            })
    }

    fn forward_to_areas(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<HomeAssistantMessage> {
        NodeAction::Batch(
            self.area_groups
                .iter_mut()
                .map(|(placement, area_group)| {
                    let placement = placement.clone();
                    area_group
                        .update(AreaMessage::State(message.clone()), config, clock, ())
                        .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
                })
                .collect(),
        )
    }

    fn subscribed_while_shown(&self) -> bool {
        self.area_groups.is_empty()
            || self.state.liveness() != Liveness::Closed
            || self.area_groups.values().any(|area_group| {
                area_group.state.liveness() != Liveness::Closed
                    || area_group.entity_rows.values().any(|entity_row| {
                        entity_row.state.liveness(&area_group.state) != Liveness::Closed
                    })
            })
    }
}

impl PanelNode for HomeAssistantGroup {
    type Message = HomeAssistantMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, HomeAssistantMessage> {
        let icon_size = config.theme.font.icon_size_px;
        match placement {
            DrawPlacement::GroupRow(layout) | DrawPlacement::IndicatorRow(layout) => MenuRow::new(
                MenuRowContent::new(IndicatorGroupFamily::HomeAssistant.title())
                    .icon(glyph_looks(server_glyph(), self.status_look(), icon_size))
                    .value(self.headline_view(config))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_header = (self.state.pin == PinState::Pinned).then(|| {
                    PanelItem::new(status_glyph(server_glyph(), self.status_look(), icon_size))
                        .value(self.headline_view(config))
                        .group_view(&self.state, config)
                });
                Row::with_children(pinned_header.into_iter().chain(self.area_groups.iter().map(
                    |(area_placement, area_group)| {
                        area_group
                            .view(config, clock, DrawPlacement::PanelItem, &self.home, ())
                            .map(move |message| {
                                HomeAssistantMessage::Area(area_placement.clone(), message)
                            })
                    },
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => status_glyph(server_glyph(), self.status_look(), icon_size),
        }
    }

    fn update(
        &mut self,
        message: HomeAssistantMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<HomeAssistantMessage> {
        match message {
            HomeAssistantMessage::Home(delivery) => {
                self.home.receive(delivery, clock);
                self.reconcile_areas(config, clock)
            }
            HomeAssistantMessage::Area(
                placement,
                AreaMessage::Entity(entity_id, EntityRowMessage::Call(service_call)),
            ) => self.service_call(config, placement, entity_id, service_call),
            HomeAssistantMessage::Area(placement, message) => {
                let Some(area_group) = self.area_groups.get_mut(&placement) else {
                    return NodeAction::None;
                };
                area_group
                    .update(message, config, clock, ())
                    .map(move |message| HomeAssistantMessage::Area(placement.clone(), message))
            }
            HomeAssistantMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.restored.update(&message);
                let changed = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_areas(&message, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<HomeAssistantMessage> {
        match self.login(config) {
            Ok(login) if self.subscribed_while_shown() => self.system_bus.subscription(|bus| {
                source_subscription(LabelledHomeSource {
                    system_bus: bus,
                    home_assistant_login: login,
                })
                .map(HomeAssistantMessage::Home)
            }),
            Ok(_) | Err(_) => Subscription::none(),
        }
    }
}
