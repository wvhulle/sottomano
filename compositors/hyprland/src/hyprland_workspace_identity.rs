use std::{
    hash::{DefaultHasher, Hash, Hasher},
    io,
};

use serde::Deserialize;
use sottomano_compositor_model::compositor_ids::WorkspaceId;

use crate::hyprland_socket_connection::hyprland_request;

const ADDRESSED_WORKSPACE_KEY_BIT: u64 = 1 << 63;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum HyprlandWorkspaceKind {
    Normal,
    Special,
    #[default]
    #[serde(other)]
    Unstated,
}

#[derive(Debug, Deserialize)]
pub struct HyprlandWorkspaceReference {
    #[serde(default)]
    id: Option<i64>,
    #[serde(default)]
    address: Option<String>,
    #[serde(rename = "type", default)]
    kind: HyprlandWorkspaceKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HyprlandWorkspaceNumber(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpecialHyprlandWorkspace;

impl TryFrom<i64> for HyprlandWorkspaceNumber {
    type Error = SpecialHyprlandWorkspace;

    fn try_from(listed_number: i64) -> Result<Self, SpecialHyprlandWorkspace> {
        match u64::try_from(listed_number) {
            Ok(0) | Err(_) => Err(SpecialHyprlandWorkspace),
            Ok(regular_number) => Ok(HyprlandWorkspaceNumber(regular_number)),
        }
    }
}

impl From<HyprlandWorkspaceNumber> for u64 {
    fn from(number: HyprlandWorkspaceNumber) -> Self {
        number.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegularHyprlandWorkspace {
    Numbered { number: HyprlandWorkspaceNumber },
    Addressed { address: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HyprlandWorkspaceIdentity {
    Regular(RegularHyprlandWorkspace),
    Special,
    Unassigned,
}

impl From<&HyprlandWorkspaceReference> for HyprlandWorkspaceIdentity {
    fn from(reference: &HyprlandWorkspaceReference) -> Self {
        if reference.kind == HyprlandWorkspaceKind::Special {
            return HyprlandWorkspaceIdentity::Special;
        }
        if let Some(listed_number) = reference.id {
            return match HyprlandWorkspaceNumber::try_from(listed_number) {
                Ok(number) => {
                    HyprlandWorkspaceIdentity::Regular(RegularHyprlandWorkspace::Numbered {
                        number,
                    })
                }
                Err(SpecialHyprlandWorkspace) => HyprlandWorkspaceIdentity::Special,
            };
        }
        match reference.address.as_deref() {
            Some(address) if !address.is_empty() => {
                HyprlandWorkspaceIdentity::Regular(RegularHyprlandWorkspace::Addressed {
                    address: address.to_owned(),
                })
            }
            Some(_) | None => HyprlandWorkspaceIdentity::Unassigned,
        }
    }
}

fn hashed_workspace_address(address: &str) -> u64 {
    let mut address_hasher = DefaultHasher::new();
    address.hash(&mut address_hasher);
    address_hasher.finish()
}

impl RegularHyprlandWorkspace {
    #[must_use]
    pub fn workspace_key(&self) -> WorkspaceId {
        WorkspaceId::from(match self {
            RegularHyprlandWorkspace::Numbered { number } => u64::from(*number),
            RegularHyprlandWorkspace::Addressed { address } => {
                ADDRESSED_WORKSPACE_KEY_BIT | hashed_workspace_address(address)
            }
        })
    }
}

pub async fn hyprland_workspace_with_key(
    workspace_key: WorkspaceId,
) -> io::Result<Option<RegularHyprlandWorkspace>> {
    let listed: Vec<HyprlandWorkspaceReference> =
        serde_json::from_str(&hyprland_request("j/workspaces").await?)?;
    Ok(listed
        .iter()
        .map(HyprlandWorkspaceIdentity::from)
        .find_map(|identity| match identity {
            HyprlandWorkspaceIdentity::Regular(regular)
                if regular.workspace_key() == workspace_key =>
            {
                Some(regular)
            }
            HyprlandWorkspaceIdentity::Regular(_)
            | HyprlandWorkspaceIdentity::Special
            | HyprlandWorkspaceIdentity::Unassigned => None,
        }))
}
