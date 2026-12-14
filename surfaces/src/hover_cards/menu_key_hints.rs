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

#[must_use]
pub fn hinted_topic(
    key: &Key,
    physical_key: Physical,
    modifiers: Modifiers,
) -> Option<GroupMenuTopic> {
    if HintModifiers::from(modifiers) == HintModifiers::Released {
        return None;
    }
    let letter = key.to_latin(physical_key)?.to_ascii_uppercase();
    GroupMenuTopic::ALL
        .into_iter()
        .find(|topic| topic.hint_letter() == letter)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Code;

    use super::*;

    const COMPOSITOR_CTRL_SUPER_LETTERS: [char; 9] = ['C', 'F', 'H', 'I', 'J', 'K', 'L', 'R', 'U'];

    fn pressed(letter: &str, code: Code, modifiers: Modifiers) -> Option<GroupMenuTopic> {
        hinted_topic(
            &Key::Character(letter.into()),
            Physical::Code(code),
            modifiers,
        )
    }

    #[test]
    fn hint_letters_are_unique() {
        GroupMenuTopic::ALL.into_iter().for_each(|topic| {
            assert_eq!(
                GroupMenuTopic::ALL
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
        GroupMenuTopic::ALL.into_iter().for_each(|topic| {
            assert!(!COMPOSITOR_CTRL_SUPER_LETTERS.contains(&topic.hint_letter()));
        });
    }

    #[test]
    fn letter_with_super_and_ctrl_picks_its_topic() {
        assert_eq!(
            pressed("n", Code::KeyN, Modifiers::CTRL | Modifiers::LOGO),
            Some(GroupMenuTopic::Network)
        );
    }

    #[test]
    fn letter_without_both_modifiers_picks_nothing() {
        assert_eq!(pressed("n", Code::KeyN, Modifiers::CTRL), None);
        assert_eq!(pressed("n", Code::KeyN, Modifiers::LOGO), None);
        assert_eq!(pressed("n", Code::KeyN, Modifiers::empty()), None);
    }
}
