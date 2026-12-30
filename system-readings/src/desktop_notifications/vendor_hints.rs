use std::collections::HashMap;

use zbus::OwnedVariant;

use crate::desktop_notifications::spec_hints::hint_str;

const STACK_TAG_HINTS: [&str; 2] = ["x-dunst-stack-tag", "x-canonical-private-synchronous"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum StackTag {
    Tagged(String),
    #[default]
    Untagged,
}

impl StackTag {
    #[must_use]
    pub fn yields_window_to(&self, arriving_tag: &StackTag) -> bool {
        let StackTag::Tagged(shown_tag) = self else {
            return true;
        };
        match arriving_tag {
            StackTag::Tagged(arriving_tag) => shown_tag == arriving_tag,
            StackTag::Untagged => true,
        }
    }
}

#[must_use]
pub fn stack_tag(hints: &HashMap<String, OwnedVariant>) -> StackTag {
    STACK_TAG_HINTS
        .iter()
        .find_map(|hint_name| hint_str(hints, hint_name))
        .map_or(StackTag::Untagged, StackTag::Tagged)
}

#[cfg(test)]
mod tests {
    use super::StackTag;

    #[test]
    fn differently_tagged_toasts_share_a_window() {
        let first_download = StackTag::Tagged("firefox-download-1".to_owned());
        let second_download = StackTag::Tagged("firefox-download-2".to_owned());
        assert!(!first_download.yields_window_to(&second_download));
        assert!(first_download.yields_window_to(&first_download));
        assert!(first_download.yields_window_to(&StackTag::Untagged));
        assert!(StackTag::Untagged.yields_window_to(&second_download));
    }
}
