use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::Config;

use super::NotificationGroupMessage;
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::agenda_menu::quiet_schedule_group::quiet_window::QuietPhase,
};

#[derive(Clone, Copy)]
pub struct NotificationStatus {
    pub quiet_phase: QuietPhase,
    pub live: usize,
    pub held: usize,
}

impl NotificationStatus {
    pub(super) fn hover_card(self) -> Vec<Section> {
        if self.held > 0 {
            vec![Section::new(
                "Counts",
                dictionary_table([LabeledValue::new(
                    "Held until do not disturb ends",
                    Quantity::count(self.held),
                )]),
            )]
        } else {
            vec![]
        }
    }
}

pub struct PendingNotifications {
    pub status: NotificationStatus,
}

impl<'model> PanelNode<'model> for PendingNotifications {
    type Message = NotificationGroupMessage;
    type Interaction = NotificationGroupMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Pending notifications")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.status.quiet_phase {
            QuietPhase::Active => Phosphor::ChatCircleSlash(Weight::Regular).into(),
            QuietPhase::Inactive => Phosphor::ChatCircle(Weight::Regular).into(),
        })
    }

    fn status(&self) -> StatusLook {
        match self.status.quiet_phase {
            QuietPhase::Inactive if self.status.live > 0 => StatusLook::default(),
            QuietPhase::Active | QuietPhase::Inactive => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.status.hover_card()
    }
}

impl<'model> Indicator<'model> for PendingNotifications {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: match self.status.live + self.status.held {
                0 => ReadoutBadge::Unbadged,
                count => ReadoutBadge::Counted(count),
            },
            ..IndicatorReadout::default()
        }
    }
}
