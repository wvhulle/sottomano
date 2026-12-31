use sottomano_bus_contract::window_notifications::action_meanings::ActionMeaning;

pub(super) fn inferred_action_meaning(action_key: &str, action_label: &str) -> ActionMeaning {
    recognised_meaning(action_key)
        .or_else(|| recognised_meaning(action_label))
        .unwrap_or(ActionMeaning::Unrecognised)
}

fn recognised_meaning(action_text: &str) -> Option<ActionMeaning> {
    let words: Vec<String> = action_text
        .replace(['\'', '’'], "")
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mentions = |wanted: &str| words.iter().any(|word| word == wanted);
    if mentions("not") && mentions("now") {
        return Some(ActionMeaning::Postpone);
    }
    if mentions("mark") && mentions("read") {
        return Some(ActionMeaning::MarkRead);
    }
    if mentions("folder") {
        return Some(ActionMeaning::ShowInFolder);
    }
    words
        .iter()
        .find_map(|word| overriding_word_meaning(word))
        .or_else(|| words.iter().find_map(|word| plain_word_meaning(word)))
}

fn overriding_word_meaning(word: &str) -> Option<ActionMeaning> {
    match word {
        "no" | "not" | "dont" | "never" | "deny" | "decline" | "reject" | "refuse" | "disallow"
        | "block" => Some(ActionMeaning::Decline),
        "later" | "snooze" | "postpone" | "remind" | "defer" => Some(ActionMeaning::Postpone),
        "delete" | "remove" | "trash" | "discard" => Some(ActionMeaning::Delete),
        _ => None,
    }
}

fn plain_word_meaning(word: &str) -> Option<ActionMeaning> {
    match word {
        "accept" | "allow" | "approve" | "yes" | "ok" | "okay" | "confirm" | "agree" | "answer"
        | "join" | "continue" | "install" | "update" | "upgrade" => Some(ActionMeaning::Accept),
        "cancel" | "stop" | "abort" | "end" => Some(ActionMeaning::Cancel),
        "open" | "view" | "show" | "read" | "details" | "activate" => Some(ActionMeaning::Open),
        "retry" | "again" | "restart" | "reload" | "refresh" => Some(ActionMeaning::Retry),
        "reply" | "respond" => Some(ActionMeaning::Reply),
        "copy" => Some(ActionMeaning::Copy),
        "move" => Some(ActionMeaning::MoveWindow),
        "quit" | "exit" | "kill" => Some(ActionMeaning::Quit),
        "dismiss" | "close" | "ignore" | "hide" | "mute" => Some(ActionMeaning::Dismiss),
        "settings" | "preferences" | "configure" | "options" => Some(ActionMeaning::Settings),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_key_decides_before_the_label() {
        assert_eq!(
            inferred_action_meaning("deny", "Autoriser"),
            ActionMeaning::Decline
        );
        assert_eq!(
            inferred_action_meaning("show-in-folder", "Reveal"),
            ActionMeaning::ShowInFolder
        );
    }

    #[test]
    fn an_opaque_key_leaves_the_label_to_decide() {
        assert_eq!(
            inferred_action_meaning("0", "Mark as read"),
            ActionMeaning::MarkRead
        );
        assert_eq!(
            inferred_action_meaning("1", "Read more"),
            ActionMeaning::Open
        );
    }

    #[test]
    fn a_refusal_or_delay_wins_over_the_action_it_names() {
        assert_eq!(
            inferred_action_meaning("0", "Don't allow"),
            ActionMeaning::Decline
        );
        assert_eq!(
            inferred_action_meaning("0", "Don’t allow"),
            ActionMeaning::Decline
        );
        assert_eq!(
            inferred_action_meaning("0", "Update later"),
            ActionMeaning::Postpone
        );
        assert_eq!(
            inferred_action_meaning("0", "Not now"),
            ActionMeaning::Postpone
        );
        assert_eq!(
            inferred_action_meaning("0", "Move to trash"),
            ActionMeaning::Delete
        );
    }

    #[test]
    fn keywords_inside_longer_words_do_not_count() {
        assert_eq!(
            inferred_action_meaning("0", "Openness"),
            ActionMeaning::Unrecognised
        );
        assert_eq!(
            inferred_action_meaning("0", "Disallow"),
            ActionMeaning::Decline
        );
    }

    #[test]
    fn unknown_wording_is_unrecognised() {
        assert_eq!(
            inferred_action_meaning("0", "Archive thread"),
            ActionMeaning::Unrecognised
        );
    }
}
