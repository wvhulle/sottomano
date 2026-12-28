use serde::Serialize;
pub mod entity_controls;
mod entity_state_diffs;
mod labelled_registry;
mod session_commands;
mod websocket_session;

#[cfg(test)]
mod labelled_home_tests;

use std::path::PathBuf;

use futures::{Stream, StreamExt, stream};
use serde::Deserialize;
use serde_json::Value;

pub use self::websocket_session::HomeAssistantFailure;
use self::{
    entity_controls::EntityControl,
    entity_state_diffs::EntityStates,
    labelled_registry::LabelledRegistry,
    session_commands::{RegistryChange, SessionCommand},
    websocket_session::{CommandId, HomeAssistantSession, ServerMessage},
};
use crate::{
    ReadCadence, Source, SourcePresence, network_connectivity::internet_connectivity_gate,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HomeAssistantLogin {
    pub server_url: String,
    pub label: String,
    pub access_token: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AreaPlacement {
    Named { area_name: String, area_id: String },
    Unplaced,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "String")]
pub enum EntityIcon {
    Named(String),
    #[default]
    DomainDefault,
}

impl From<String> for EntityIcon {
    fn from(icon_name: String) -> Self {
        EntityIcon::Named(icon_name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeEntity {
    pub entity_id: String,
    pub friendly_name: String,
    pub state_text: String,
    pub icon: EntityIcon,
    pub control: EntityControl,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HomeArea {
    pub placement: AreaPlacement,
    pub entities: Vec<HomeEntity>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LabelledHome {
    pub areas: Vec<HomeArea>,
}

impl From<HomeAssistantFailure> for SourcePresence {
    fn from(_failure: HomeAssistantFailure) -> Self {
        SourcePresence::Present
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntitiesSubscription {
    Subscribed(CommandId),
    Unsubscribed,
}

struct EntityWatch {
    login: HomeAssistantLogin,
    session: HomeAssistantSession,
    registry: LabelledRegistry,
    states: EntityStates,
    entities_subscription: EntitiesSubscription,
    registry_subscriptions: Vec<CommandId>,
}

enum WatchStep {
    Connecting(HomeAssistantLogin),
    Watching(Box<EntityWatch>),
    Ended,
}

enum ResubscribedHome {
    Known(Result<LabelledHome, HomeAssistantFailure>),
    AwaitingStates,
}

async fn registry_subscription(
    session: &mut HomeAssistantSession,
    event_type: RegistryChange,
) -> Result<CommandId, HomeAssistantFailure> {
    session
        .subscription(SessionCommand::SubscribeEvents { event_type })
        .await
}

async fn connected_watch(login: HomeAssistantLogin) -> Result<EntityWatch, HomeAssistantFailure> {
    let mut session = HomeAssistantSession::authenticated(&login).await?;
    let registry_subscriptions = vec![
        registry_subscription(&mut session, RegistryChange::Entity).await?,
        registry_subscription(&mut session, RegistryChange::Device).await?,
        registry_subscription(&mut session, RegistryChange::Area).await?,
        registry_subscription(&mut session, RegistryChange::Label).await?,
    ];
    Ok(EntityWatch {
        login,
        session,
        registry: LabelledRegistry::default(),
        states: EntityStates::default(),
        entities_subscription: EntitiesSubscription::Unsubscribed,
        registry_subscriptions,
    })
}

impl EntityWatch {
    async fn resubscribed(&mut self) -> Result<(), HomeAssistantFailure> {
        if let EntitiesSubscription::Subscribed(subscription) = self.entities_subscription {
            self.entities_subscription = EntitiesSubscription::Unsubscribed;
            self.session
                .command_reply::<Value>(SessionCommand::UnsubscribeEvents { subscription })
                .await?;
        }
        self.states = EntityStates::default();
        self.registry = LabelledRegistry::fetched(&mut self.session, &self.login.label).await?;
        let entity_ids: Vec<String> = self
            .registry
            .labelled_entity_ids()
            .into_iter()
            .map(str::to_owned)
            .collect();
        if !entity_ids.is_empty() {
            self.entities_subscription = EntitiesSubscription::Subscribed(
                self.session
                    .subscription(SessionCommand::SubscribeEntities { entity_ids })
                    .await?,
            );
        }
        Ok(())
    }

    async fn resubscribed_home(&mut self) -> ResubscribedHome {
        match self.resubscribed().await {
            Err(failure) => ResubscribedHome::Known(Err(failure)),
            Ok(()) => match self.entities_subscription {
                EntitiesSubscription::Unsubscribed => {
                    ResubscribedHome::Known(Ok(LabelledHome::default()))
                }
                EntitiesSubscription::Subscribed(_) => ResubscribedHome::AwaitingStates,
            },
        }
    }
}

async fn next_watched_home(
    step: WatchStep,
) -> Option<(Result<LabelledHome, HomeAssistantFailure>, WatchStep)> {
    let mut watch = match step {
        WatchStep::Ended => return None,
        WatchStep::Watching(watch) => watch,
        WatchStep::Connecting(login) => {
            let mut watch = match connected_watch(login).await {
                Ok(watch) => Box::new(watch),
                Err(failure) => return Some((Err(failure), WatchStep::Ended)),
            };
            if let ResubscribedHome::Known(home) = watch.resubscribed_home().await {
                return Some((home, WatchStep::Watching(watch)));
            }
            watch
        }
    };
    loop {
        match watch.session.next_message().await {
            Err(failure) => return Some((Err(failure), WatchStep::Connecting(watch.login))),
            Ok(ServerMessage::Event { id, event })
                if watch.entities_subscription == EntitiesSubscription::Subscribed(id) =>
            {
                if let Err(failure) = watch.states.apply_event(event) {
                    return Some((Err(failure), WatchStep::Ended));
                }
                return Some(match watch.registry.labelled_home(&watch.states) {
                    Ok(home) => (Ok(home), WatchStep::Watching(watch)),
                    Err(failure) => (Err(failure), WatchStep::Ended),
                });
            }
            Ok(ServerMessage::Event { id, .. }) if watch.registry_subscriptions.contains(&id) => {
                if let ResubscribedHome::Known(home) = watch.resubscribed_home().await {
                    return Some((home, WatchStep::Watching(watch)));
                }
            }
            Ok(_) => {}
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct LabelledHomeSource {
    pub system_bus: SystemBus,
    pub home_assistant_login: HomeAssistantLogin,
}

impl Source for LabelledHomeSource {
    type Value = LabelledHome;
    type SourceError = HomeAssistantFailure;

    const NAME: &'static str = "Home Assistant";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(self.system_bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<LabelledHome, Self::SourceError>> + Send + 'static {
        stream::unfold(
            WatchStep::Connecting(self.home_assistant_login),
            next_watched_home,
        )
        .chain(stream::pending())
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
