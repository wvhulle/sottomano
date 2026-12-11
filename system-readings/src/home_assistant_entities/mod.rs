pub mod entity_controls;
mod entity_state_diffs;
mod labelled_registry;
mod websocket_session;

#[cfg(test)]
mod labelled_home_tests;

use std::path::PathBuf;

use futures::{Stream, StreamExt, stream};

pub use self::websocket_session::HomeAssistantFailure;
use self::{
    entity_controls::EntityControl,
    entity_state_diffs::EntityStates,
    labelled_registry::LabelledRegistry,
    websocket_session::{HomeAssistantSession, ServerMessage},
};
use crate::{
    SnapshotFetch, SnapshotSource, SourcePresence, delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::protocol_peer_reconnects::subscribed,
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

#[derive(Debug, Clone, PartialEq)]
pub struct HomeEntity {
    pub entity_id: String,
    pub friendly_name: String,
    pub state_text: String,
    pub icon_name: Option<String>,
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

struct EntityWatch {
    session: HomeAssistantSession,
    registry: LabelledRegistry,
    states: EntityStates,
    entities_subscription: u64,
    registry_subscriptions: Vec<u64>,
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
        (0, vec![Ok(LabelledHome::default())])
    } else {
        let subscription_id = session
            .subscription(serde_json::json!({
                "type": "subscribe_entities",
                "entity_ids": labelled_entity_ids,
            }))
            .await?;
        (subscription_id, Vec::new())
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
            Ok(ServerMessage::Event { id, event }) if id == watch.entities_subscription => {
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

impl SnapshotSource for LabelledHome {
    type Error = HomeAssistantFailure;
    type StreamInputs = HomeAssistantLogin;

    const NAME: &'static str = "Home Assistant";

    fn snapshot_stream(
        login: HomeAssistantLogin,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        subscribed(login, watched_home)
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}
