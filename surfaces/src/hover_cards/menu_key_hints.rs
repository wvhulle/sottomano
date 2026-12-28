use iced::keyboard::{Key, Modifiers, key::Physical};

use crate::menu_handles::menu_paths::MenuPath;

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
    pub topic: MenuPath,
    pub modifiers: HintModifiers,
}

#[must_use]
pub fn hinted_topic(key: &Key, physical_key: Physical) -> Option<MenuPath> {
    let letter = key.to_latin(physical_key)?.to_ascii_uppercase();
    let Ok(topic) = MenuPath::try_from(letter) else {
        return None;
    };
    Some(topic)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Code;

    use super::*;
    use crate::menu_handles::{menu_labels::MenuLabel, zone_menu_keys::TopStartMenuKey};

    const COMPOSITOR_CTRL_SUPER_LETTERS: [char; 9] = ['C', 'F', 'H', 'I', 'J', 'K', 'L', 'R', 'U'];

    fn pressed(letter: &str, code: Code) -> Option<MenuPath> {
        hinted_topic(&Key::Character(letter.into()), Physical::Code(code))
    }

    #[test]
    fn a_letter_opens_the_menu_that_shows_it() {
        ('A'..='Z').for_each(|letter| match MenuPath::try_from(letter) {
            Ok(menu) => assert_eq!(MenuLabel::from(menu).hint_letter, letter),
            Err(unhinted) => assert_eq!(unhinted.letter, letter),
        });
    }

    #[test]
    fn hint_letters_avoid_compositor_binds() {
        COMPOSITOR_CTRL_SUPER_LETTERS
            .into_iter()
            .for_each(|letter| assert!(MenuPath::try_from(letter).is_err()));
    }

    #[test]
    fn letter_picks_its_topic() {
        assert_eq!(
            pressed("n", Code::KeyN),
            Some(MenuPath::from(TopStartMenuKey::Network))
        );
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
