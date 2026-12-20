use iced::keyboard::{Key, Modifiers, key::Physical};

use crate::menu_handles::group_menu_topic::GroupMenuTopic;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MenuHints {
    #[default]
    Hidden,
    Shown {
        output: String,
    },
}

impl MenuHints {
    #[must_use]
    pub fn letters_on(&self, panel_output: &str) -> HintLetters {
        match self {
            MenuHints::Shown { output } if output == panel_output => HintLetters::Shown,
            MenuHints::Shown { .. } | MenuHints::Hidden => HintLetters::Hidden,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintLetters {
    Shown,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintModifiers {
    Held,
    Released,
}

impl From<Modifiers> for HintModifiers {
    fn from(modifiers: Modifiers) -> Self {
        if modifiers.control() && modifiers.logo() {
            HintModifiers::Held
        } else {
            HintModifiers::Released
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HintLetterPress {
    pub topic: GroupMenuTopic,
    pub modifiers: HintModifiers,
}

#[must_use]
pub fn hinted_topic(key: &Key, physical_key: Physical) -> Option<GroupMenuTopic> {
    let letter = key.to_latin(physical_key)?.to_ascii_uppercase();
    let Ok(topic) = GroupMenuTopic::try_from(letter) else {
        return None;
    };
    Some(topic)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Code;

    use super::*;

    const COMPOSITOR_CTRL_SUPER_LETTERS: [char; 9] = ['C', 'F', 'H', 'I', 'J', 'K', 'L', 'R', 'U'];

    const HINTED_TOPICS: [GroupMenuTopic; 15] = [
        GroupMenuTopic::Hardware,
        GroupMenuTopic::Storage,
        GroupMenuTopic::Network,
        GroupMenuTopic::Agenda,
        GroupMenuTopic::Media,
        GroupMenuTopic::Gaming,
        GroupMenuTopic::Home,
        GroupMenuTopic::Display,
        GroupMenuTopic::Virtualization,
        GroupMenuTopic::Services,
        GroupMenuTopic::Session,
        GroupMenuTopic::Settings,
        GroupMenuTopic::Applications,
        GroupMenuTopic::WindowMenuBar,
        GroupMenuTopic::SessionPower,
    ];

    fn pressed(letter: &str, code: Code) -> Option<GroupMenuTopic> {
        hinted_topic(&Key::Character(letter.into()), Physical::Code(code))
    }

    #[test]
    fn hint_letters_are_unique() {
        HINTED_TOPICS.into_iter().for_each(|topic| {
            assert_eq!(
                HINTED_TOPICS
                    .into_iter()
                    .filter(|other| other.hint_letter() == topic.hint_letter())
                    .count(),
                1,
                "{topic:?} shares its letter"
            );
        });
    }

    #[test]
    fn hint_letters_avoid_compositor_binds() {
        HINTED_TOPICS.into_iter().for_each(|topic| {
            assert!(!COMPOSITOR_CTRL_SUPER_LETTERS.contains(&topic.hint_letter()));
        });
    }

    #[test]
    fn letter_picks_its_topic() {
        assert_eq!(pressed("n", Code::KeyN), Some(GroupMenuTopic::Network));
    }

    #[test]
    fn unhinted_letter_picks_nothing() {
        assert_eq!(pressed("q", Code::KeyQ), None);
    }

    #[test]
    fn held_needs_both_super_and_ctrl() {
        assert_eq!(
            HintModifiers::from(Modifiers::CTRL | Modifiers::LOGO),
            HintModifiers::Held
        );
        assert_eq!(
            HintModifiers::from(Modifiers::CTRL),
            HintModifiers::Released
        );
        assert_eq!(
            HintModifiers::from(Modifiers::LOGO),
            HintModifiers::Released
        );
    }
}
