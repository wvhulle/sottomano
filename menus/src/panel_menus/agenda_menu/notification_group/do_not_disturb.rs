use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{MouseGesture, hover_card_body::Section},
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use super::NotificationGroupMessage;
use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::agenda_menu::quiet_schedule_group::{
        QuietScheduleGroup, quiet_window::QuietPhase,
    },
};

pub struct DoNotDisturb<'model> {
    pub quiet_phase: QuietPhase,
    pub quiet_schedule: &'model QuietScheduleGroup,
}

impl<'model> PanelNode<'model> for DoNotDisturb<'model> {
    type Message = NotificationGroupMessage;
    type Interaction = NotificationGroupMessage;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Do not disturb")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Prohibit(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        StatusLook::from(self.quiet_phase)
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.quiet_schedule.do_not_disturb_hover_card(clock)
    }
}

impl<'model> Indicator<'model> for DoNotDisturb<'model> {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, NotificationGroupMessage> {
        match gesture {
            MouseGesture::LeftClick => Press::Switches {
                position: self.quiet_phase.into(),
                does: match self.quiet_phase {
                    QuietPhase::Active => "end do not disturb now",
                    QuietPhase::Inactive => "start do not disturb now",
                },
                interaction: NotificationGroupMessage::ToggleDoNotDisturb,
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
