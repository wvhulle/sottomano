use std::convert::Infallible;

use serde::{Deserialize, Serialize};
use sottomano_system_readings::home_assistant_entities::AreaPlacement;

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::child_identity::ChildIdentity, menu_handles::menu_group_keys::HomeGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HomeIndicatorPath {
    Area(AreaPlacement, String),
}

impl From<&HomeIndicatorPath> for HomeGroupKey {
    fn from(path: &HomeIndicatorPath) -> Self {
        match path {
            HomeIndicatorPath::Area(placement, _) => HomeGroupKey::Area(placement.clone()),
        }
    }
}

impl<'path> From<&'path HomeIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path HomeIndicatorPath) -> Self {
        match path {
            HomeIndicatorPath::Area(_, child) => child,
        }
    }
}

impl From<PlacedChild<HomeGroupKey, Infallible>> for IndicatorPath {
    fn from(placed: PlacedChild<HomeGroupKey, Infallible>) -> Self {
        match placed.child {}
    }
}

impl From<PlacedChild<HomeGroupKey, String>> for IndicatorPath {
    fn from(placed: PlacedChild<HomeGroupKey, String>) -> Self {
        let HomeGroupKey::Area(placement) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::from(HomeIndicatorPath::Area(placement, placed.child))
    }
}
