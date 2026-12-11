pub mod timer;

use std::{future::ready, time::Duration};

use iced::futures::{Stream, StreamExt, stream};
use sottomano_system_readings::{
    login_session_presence::{
        idle_session_actions::IdleAction,
        session_power_actions::SessionAction,
        wayland_idle_notify::{IdleNotifier, IdleTrigger, InputOrInhibitors, TaggedEdge},
    },
    system_protocol_clients::{
        protocol_peer_reconnects::subscribed, wayland_protocol_errors::WaylandProtocolError,
    },
};

const LADDER: [Duration; 16] = [
    Duration::ZERO,
    Duration::from_secs(10),
    Duration::from_secs(30),
    Duration::from_mins(1),
    Duration::from_mins(2),
    Duration::from_mins(5),
    Duration::from_mins(10),
    Duration::from_mins(15),
    Duration::from_mins(30),
    Duration::from_hours(1),
    Duration::from_hours(2),
    Duration::from_hours(3),
    Duration::from_hours(4),
    Duration::from_hours(6),
    Duration::from_hours(12),
    Duration::from_hours(24),
];

#[allow(clippy::cast_precision_loss)]
pub const MAX_POSITION: f32 = LADDER.len() as f32;

#[allow(clippy::cast_precision_loss)]
#[must_use]
pub fn position(timeout: IdleTimeout) -> f32 {
    let IdleTimeout::After(timeout) = timeout else {
        return MAX_POSITION;
    };
    (0..LADDER.len())
        .min_by_key(|rung| LADDER[*rung].abs_diff(timeout))
        .map_or(MAX_POSITION, |rung| rung as f32)
}

#[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
#[must_use]
pub fn timeout_at(position: f32) -> IdleTimeout {
    match LADDER.get(position.round().max(0.0) as usize) {
        Some(timeout) => IdleTimeout::After(*timeout),
        None => IdleTimeout::Never,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleTimeout {
    Never,
    After(Duration),
}

pub type ActionTrigger = IdleTrigger<IdleAction>;

pub type IdleActionEdge = TaggedEdge<IdleAction>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmedIdleChain {
    pub triggers: Vec<ActionTrigger>,
    pub standby_performs: SessionAction,
}

impl ArmedIdleChain {
    #[must_use]
    pub fn performed_action(&self, stage: IdleAction) -> SessionAction {
        match stage {
            IdleAction::Sleep => self.standby_performs,
            IdleAction::Lock
            | IdleAction::ScreenOff
            | IdleAction::Hibernate
            | IdleAction::PowerOff => stage.session_action(),
        }
    }
}

pub fn performed_idle_action_edges(
    armed_chain: ArmedIdleChain,
) -> impl Stream<Item = IdleActionEdge> + Send {
    subscribed(armed_chain, |armed_chain| async move {
        let mut notifier = IdleNotifier::<IdleAction, InputOrInhibitors>::connect().await?;
        notifier.arm(&armed_chain.triggers);
        Ok::<_, WaylandProtocolError>(stream::unfold(
            (notifier, armed_chain),
            |(mut notifier, armed_chain)| async move {
                match notifier.edges().await {
                    Ok(edges) => Some((Ok(edges), (notifier, armed_chain))),
                    Err(failure) => {
                        tracing::warn!("idle daemon: {failure}");
                        None
                    }
                }
            },
        ))
    })
    .filter_map(|edges| {
        ready(
            edges
                .inspect_err(|failure| tracing::warn!("idle daemon: {failure}"))
                .ok(),
        )
    })
    .flat_map(stream::iter)
}
