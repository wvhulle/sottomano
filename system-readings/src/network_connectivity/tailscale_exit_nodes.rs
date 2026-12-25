use std::{future::ready, time::Duration};

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt, stream};
use sottomano_app_integration::finished_commands::{self, successful_stdout};
use tokio::process::Command;

use crate::{
    PolledSource, ReadCadence, Source,
    backing_service_availability::Availability,
    network_connectivity::tailscale_status::{
        Error, ExitNodeOffer, ExitNodeUse, NodeLastSeen, TailscaleNodeJson, TailscalePrefsJson,
        TailscaleStatusJson,
    },
    source_loops::poll_loop,
    system_protocol_clients::command_availability::program_availability,
};

const TAILSCALE_EXIT_NODES_POLLING: Duration = Duration::from_secs(10);

const RUNNING_BACKEND_STATE: &str = "Running";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitNodeReachability {
    Online,
    OfflineSince(DateTime<Utc>),
    OfflineNeverSeen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitNodeOption {
    pub name: String,
    pub ip: String,
    pub reachability: ExitNodeReachability,
    pub node_use: ExitNodeUse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitNodeChoices {
    pub options: Vec<ExitNodeOption>,
    pub offer: ExitNodeOffer,
    pub lan_access: ExitNodeLanAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitNodeLanAccess {
    Allowed,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitNodeControl {
    Switchable(ExitRoutingSwitch),
    BlockedByOffering,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TailscaleExitNodes {
    NotRunning,
    Running(ExitNodeChoices),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitRoutingSwitch {
    UseExitNode { ip: String },
    StopUsingExitNode,
    AllowLanAccess,
    BlockLanAccess,
}

impl ExitNodeOption {
    fn addressed_peer(peer: &TailscaleNodeJson) -> Option<Self> {
        let ip = peer.tailscale_ips.first()?.to_string();
        let reachability = if peer.online {
            ExitNodeReachability::Online
        } else {
            match peer.last_seen {
                NodeLastSeen::At(last_seen) => ExitNodeReachability::OfflineSince(last_seen),
                NodeLastSeen::Never => ExitNodeReachability::OfflineNeverSeen,
            }
        };
        Some(Self {
            name: peer.short_name(),
            ip,
            reachability,
            node_use: if peer.carries_exit_traffic {
                ExitNodeUse::InUse
            } else {
                ExitNodeUse::Unused
            },
        })
    }
}

impl ExitNodeChoices {
    #[must_use]
    pub fn control_for_option(&self, option: &ExitNodeOption) -> ExitNodeControl {
        if option.node_use == ExitNodeUse::InUse {
            ExitNodeControl::Switchable(ExitRoutingSwitch::StopUsingExitNode)
        } else if option.reachability != ExitNodeReachability::Online {
            ExitNodeControl::Offline
        } else if self.offer != ExitNodeOffer::NotOffered {
            ExitNodeControl::BlockedByOffering
        } else {
            ExitNodeControl::Switchable(ExitRoutingSwitch::UseExitNode {
                ip: option.ip.clone(),
            })
        }
    }

    #[must_use]
    pub fn lan_access_switch(&self) -> ExitRoutingSwitch {
        match self.lan_access {
            ExitNodeLanAccess::Allowed => ExitRoutingSwitch::BlockLanAccess,
            ExitNodeLanAccess::Blocked => ExitRoutingSwitch::AllowLanAccess,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct TailscaleExitNodesSource;

impl Source for TailscaleExitNodesSource {
    type Value = TailscaleExitNodes;
    type SourceError = Error;

    const NAME: &'static str = "Tailscale exit nodes";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        stream::once(ready(program_availability("tailscale"))).map(
            |availability| match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => {
                    Err(Error::Command(finished_commands::Error::NotInstalled {
                        program: "tailscale".to_owned(),
                    }))
                }
                .map(|_: TailscaleExitNodes| ()),
            },
        )
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for TailscaleExitNodesSource {
    const POLL_PERIOD: Duration = TAILSCALE_EXIT_NODES_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<TailscaleExitNodes, Self::SourceError> {
        let status_json = successful_stdout(
            "tailscale",
            Command::new("tailscale")
                .args(["status", "--json"])
                .output()
                .await,
        )?;
        let status: TailscaleStatusJson =
            serde_json::from_str(&status_json).map_err(|_| Error::Malformed)?;
        if status.backend_state != RUNNING_BACKEND_STATE {
            return Ok(TailscaleExitNodes::NotRunning);
        }
        let prefs_json = successful_stdout(
            "tailscale",
            Command::new("tailscale")
                .args(["debug", "prefs"])
                .output()
                .await,
        )?;
        TailscaleExitNodes::parsed_running_nodes(&status, &prefs_json)
    }
}

impl TailscaleExitNodes {
    fn parsed_running_nodes(status: &TailscaleStatusJson, prefs_json: &str) -> Result<Self, Error> {
        let prefs: TailscalePrefsJson =
            serde_json::from_str(prefs_json).map_err(|_| Error::Malformed)?;
        let mut options: Vec<ExitNodeOption> = status
            .peer
            .values()
            .filter(|peer| peer.offers_exit_node || peer.carries_exit_traffic)
            .filter_map(ExitNodeOption::addressed_peer)
            .collect();
        options.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(TailscaleExitNodes::Running(ExitNodeChoices {
            options,
            offer: ExitNodeOffer::reported_exit_offer(status, &prefs),
            lan_access: if prefs.lan_access_allowed {
                ExitNodeLanAccess::Allowed
            } else {
                ExitNodeLanAccess::Blocked
            },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATUS_FIXTURE: &str = r#"{
        "BackendState": "Running",
        "Self": {"DNSName": "ryzen.tail.ts.net.", "TailscaleIPs": ["100.1.1.9"], "ExitNodeOption": true},
        "Peer": {
            "a": {"DNSName": "zbook.tail.ts.net.", "TailscaleIPs": ["100.1.1.1"], "Online": true,
                  "ExitNodeOption": true, "LastSeen": "0001-01-01T00:00:00Z"},
            "b": {"DNSName": "tcm.tail.ts.net.", "TailscaleIPs": ["100.1.1.2"], "Online": false,
                  "ExitNodeOption": true, "LastSeen": "2026-10-21T08:00:00Z"},
            "c": {"DNSName": "phone.tail.ts.net.", "TailscaleIPs": ["100.1.1.3"], "Online": true}
        }
    }"#;
    const ADVERTISING_PREFS: &str =
        r#"{"AdvertiseRoutes": ["0.0.0.0/0", "::/0"], "ExitNodeAllowLANAccess": false}"#;

    fn parsed_choices(status_json: &str, prefs_json: &str) -> ExitNodeChoices {
        let status: TailscaleStatusJson = serde_json::from_str(status_json).expect("status");
        match TailscaleExitNodes::parsed_running_nodes(&status, prefs_json) {
            Ok(TailscaleExitNodes::Running(choices)) => choices,
            other => panic!("expected running choices, got {other:?}"),
        }
    }

    fn named_option<'choices>(
        choices: &'choices ExitNodeChoices,
        name: &str,
    ) -> &'choices ExitNodeOption {
        choices
            .options
            .iter()
            .find(|option| option.name == name)
            .expect("listed option")
    }

    #[test]
    fn advertising_blocks_using_an_exit_node() {
        let choices = parsed_choices(STATUS_FIXTURE, ADVERTISING_PREFS);
        assert_eq!(
            choices.control_for_option(named_option(&choices, "zbook")),
            ExitNodeControl::BlockedByOffering
        );
    }

    #[test]
    fn the_exit_node_in_use_can_always_be_stopped() {
        let status_in_use = STATUS_FIXTURE.replace(
            r#""LastSeen": "0001-01-01T00:00:00Z""#,
            r#""ExitNode": true"#,
        );
        let choices = parsed_choices(&status_in_use, ADVERTISING_PREFS);
        assert_eq!(
            choices.control_for_option(named_option(&choices, "zbook")),
            ExitNodeControl::Switchable(ExitRoutingSwitch::StopUsingExitNode)
        );
    }
}
