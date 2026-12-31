use sottomano_system_readings::desktop_notifications::notification_data::ActionMeaning;

use crate::glyph_icons::{
    icon_glyph::IconGlyph,
    phosphor::{Phosphor, Weight},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTone {
    Plain,
    Affirmative,
    Cautious,
    Destructive,
}

#[derive(Debug, Clone, Copy)]
pub struct ActionLook {
    pub glyph: IconGlyph,
    pub tone: ActionTone,
}

impl From<ActionMeaning> for ActionLook {
    fn from(meaning: ActionMeaning) -> Self {
        let phosphor = match meaning {
            ActionMeaning::Accept => Phosphor::Check(Weight::Regular),
            ActionMeaning::Decline => Phosphor::X(Weight::Regular),
            ActionMeaning::Postpone => Phosphor::Clock(Weight::Regular),
            ActionMeaning::Cancel => Phosphor::XCircle(Weight::Regular),
            ActionMeaning::Delete => Phosphor::Trash(Weight::Regular),
            ActionMeaning::Open => Phosphor::ArrowSquareOut(Weight::Regular),
            ActionMeaning::ShowInFolder => Phosphor::FolderOpen(Weight::Regular),
            ActionMeaning::Retry => Phosphor::ArrowClockwise(Weight::Regular),
            ActionMeaning::Reply => Phosphor::ArrowBendUpLeft(Weight::Regular),
            ActionMeaning::Copy => Phosphor::Copy(Weight::Regular),
            ActionMeaning::MoveWindow => Phosphor::ArrowSquareIn(Weight::Regular),
            ActionMeaning::Quit => Phosphor::Power(Weight::Regular),
            ActionMeaning::MarkRead => Phosphor::EnvelopeOpen(Weight::Regular),
            ActionMeaning::Dismiss => Phosphor::EyeSlash(Weight::Regular),
            ActionMeaning::Settings => Phosphor::GearSix(Weight::Regular),
            ActionMeaning::Unrecognised => Phosphor::CursorClick(Weight::Regular),
        };
        let tone = match meaning {
            ActionMeaning::Accept
            | ActionMeaning::Open
            | ActionMeaning::Retry
            | ActionMeaning::Reply
            | ActionMeaning::MoveWindow => ActionTone::Affirmative,
            ActionMeaning::Postpone | ActionMeaning::Cancel => ActionTone::Cautious,
            ActionMeaning::Decline | ActionMeaning::Delete | ActionMeaning::Quit => {
                ActionTone::Destructive
            }
            ActionMeaning::ShowInFolder
            | ActionMeaning::Copy
            | ActionMeaning::MarkRead
            | ActionMeaning::Dismiss
            | ActionMeaning::Settings
            | ActionMeaning::Unrecognised => ActionTone::Plain,
        };
        Self {
            glyph: IconGlyph::from(phosphor),
            tone,
        }
    }
}
