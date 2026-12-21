use futures::stream::FusedStream;

use crate::PushedSource;
pub mod entity_controls;
mod entity_state_diffs;
mod labelled_registry;
mod websocket_session;

#[cfg(test)]
mod labelled_home_tests;

use std::path::PathBuf;

use futures::{
    Stream, StreamExt,
    future::{Either, ready},
    stream,
};

pub use self::websocket_session::HomeAssistantFailure;
use self::{
    entity_controls::EntityControl,
    entity_state_diffs::EntityStates,
    labelled_registry::LabelledRegistry,
    websocket_session::{CommandId, HomeAssistantSession, ServerMessage},
};
use crate::{
    Source, SourcePresence,
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct HomeAssistantLogin {
    pub server_url: String,
    pub label: String,
    pub access_token: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum AreaPlacement {
    Named { area_name: String, area_id: String },
    Unplaced,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityIcon {
    Named(String),
    DomainDefault,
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
    session: HomeAssistantSession,
    registry: LabelledRegistry,
    states: EntityStates,
    entities_subscription: EntitiesSubscription,
    registry_subscriptions: Vec<CommandId>,
}

enum WatchStep {
    Watching(Box<EntityWatch>),
    Ended,
}

const REGISTRY_CHANGE_EVENTS: [&str; 4] = [
    "entity_registry_updated",
    "device_registry_updated",
    "area_registry_updated",
    "label_registry_updated",
];

async fn watched_home(
    login: HomeAssistantLogin,
) -> Result<
    impl Stream<Item = Result<LabelledHome, HomeAssistantFailure>> + Send,
    HomeAssistantFailure,
> {
    let mut session = HomeAssistantSession::authenticated(&login).await?;
    let registry = LabelledRegistry::fetched(&mut session, &login.label).await?;
    let mut registry_subscriptions = Vec::with_capacity(REGISTRY_CHANGE_EVENTS.len());
    for event_type in REGISTRY_CHANGE_EVENTS {
        registry_subscriptions.push(
            session
                .subscription(serde_json::json!({
                    "type": "subscribe_events",
                    "event_type": event_type,
                }))
                .await?,
        );
    }
    let labelled_entity_ids = registry.labelled_entity_ids();
    let (entities_subscription, unwatched_home) = if labelled_entity_ids.is_empty() {
        (
            EntitiesSubscription::Unsubscribed,
            vec![Ok(LabelledHome::default())],
        )
    } else {
        let subscription = session
            .subscription(serde_json::json!({
                "type": "subscribe_entities",
                "entity_ids": labelled_entity_ids,
            }))
            .await?;
        (EntitiesSubscription::Subscribed(subscription), Vec::new())
    };
    let watch = EntityWatch {
        session,
        registry,
        states: EntityStates::default(),
        entities_subscription,
        registry_subscriptions,
    };
    Ok(stream::iter(unwatched_home).chain(stream::unfold(
        WatchStep::Watching(Box::new(watch)),
        next_watched_home,
    )))
}

async fn next_watched_home(
    step: WatchStep,
) -> Option<(Result<LabelledHome, HomeAssistantFailure>, WatchStep)> {
    let WatchStep::Watching(mut watch) = step else {
        return None;
    };
    loop {
        match watch.session.next_message().await {
            Err(failure) => return Some((Err(failure), WatchStep::Ended)),
            Ok(ServerMessage::Event { id, event })
                if watch.entities_subscription == EntitiesSubscription::Subscribed(id) =>
            {
                if let Err(failure) = watch.states.apply_event(event) {
                    return Some((Err(failure), WatchStep::Ended));
                }
                let home = watch.registry.labelled_home(&watch.states);
                return Some((Ok(home), WatchStep::Watching(watch)));
            }
            Ok(ServerMessage::Event { id, .. }) if watch.registry_subscriptions.contains(&id) => {
                return None;
            }
            Ok(_) => {}
        }
    }
}

impl Source for LabelledHome {
    type SourceError = HomeAssistantFailure;
    type SourceInputs = OnBus<SystemBus, HomeAssistantLogin>;

    const NAME: &'static str = "Home Assistant";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PushedSource for LabelledHome {
    fn pushed_values(
        server: OnBus<SystemBus, HomeAssistantLogin>,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        stream::once(watched_home(server.inputs))
            .flat_map(|connected| match connected {
                Ok(session_updates) => Either::Left(session_updates),
                Err(connect_failure) => Either::Right(
                    stream::once(ready(Err(connect_failure))).chain(stream::pending()),
                ),
            })
            .fuse()
    }
}
