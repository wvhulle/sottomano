use std::borrow::Cow;

use diesel::{deserialize::FromSqlRow, expression::AsExpression, sql_types::Text};
use sottomano_system_readings::desktop_notifications::spec_hints::SoundRequest;
use sottomano_toml_config::severity::Severity;

use super::Section;
use crate::{
    hover_cards::{HoverTarget, IndicatorKey, MouseGesture, PinnedBreadcrumb, PressAction},
    indicator_group_key::{IndicatorGroupKey, NodeName},
    menu_handles::menu_pins::GroupMenuPin,
};

#[derive(Debug, Clone)]
pub struct HoverCard {
    pub sections: Vec<Section>,
    pub gestures: Vec<PressAction>,
    pub keybinds: Vec<KeyChordAction>,
    pub alerts: Vec<AlertLine>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyChordAction {
    pub chord: String,
    pub does: Cow<'static, str>,
}

#[derive(Debug, Clone)]
pub enum ShownHoverCard {
    Floating(HoverCard),
    Pinned {
        breadcrumb: PinnedBreadcrumb,
        card: HoverCard,
    },
}

impl HoverCard {
    pub fn new(
        sections: impl IntoIterator<Item = Section>,
        mut gestures: Vec<PressAction>,
        alerts: Vec<AlertLine>,
    ) -> Self {
        gestures.sort_by_key(|gesture| gesture.gesture);
        Self {
            sections: sections.into_iter().collect(),
            gestures,
            keybinds: Vec::new(),
            alerts,
        }
    }

    #[must_use]
    pub fn shown_for(
        self,
        target: &HoverTarget,
        group_key: &IndicatorGroupKey,
        alerts: Vec<AlertLine>,
    ) -> ShownHoverCard {
        let HoverTarget::PinnedOnPanel(panel_pin) = target else {
            return ShownHoverCard::Floating(Self { alerts, ..self });
        };
        let breadcrumb = PinnedBreadcrumb {
            group_title: NodeName::fixed(group_key.family.title()),
            pin: panel_pin.clone(),
        };
        let expands_group = matches!(panel_pin.entry, GroupMenuPin::Group(_))
            && self
                .gestures
                .iter()
                .all(|press_action| press_action.gesture != MouseGesture::LeftClick);
        let mut gestures = self.gestures;
        if expands_group {
            gestures.push(PressAction {
                gesture: MouseGesture::LeftClick,
                does: Cow::Borrowed("expand or collapse the group"),
            });
        }
        ShownHoverCard::Pinned {
            breadcrumb,
            card: Self {
                keybinds: self.keybinds,
                ..Self::new(self.sections, gestures, alerts)
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
pub enum AlertWatch {
    Watched,
    Unwatched,
}

impl AlertWatch {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            AlertWatch::Watched => AlertWatch::Unwatched,
            AlertWatch::Unwatched => AlertWatch::Watched,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimitLine {
    pub severity: Severity,
    pub condition: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlertLine {
    pub title: String,
    pub limits: Vec<LimitLine>,
    pub sound_request: SoundRequest,
    pub watch: AlertWatch,
    pub indicator: IndicatorKey,
}
