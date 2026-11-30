#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipChanges<Member> {
    pub appeared: Vec<Member>,
    pub disappeared: Vec<Member>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberBaseline<Member> {
    Awaiting,
    Delivered(Vec<Member>),
}

fn missing_from<Member: Clone, Key: PartialEq>(
    members: &[Member],
    other_members: &[Member],
    member_key: &impl Fn(&Member) -> Key,
) -> Vec<Member> {
    members
        .iter()
        .filter(|member| {
            !other_members
                .iter()
                .any(|other_member| member_key(other_member) == member_key(member))
        })
        .cloned()
        .collect()
}

#[must_use]
pub fn membership_changes<Member: Clone, Key: PartialEq>(
    previous: &MemberBaseline<Member>,
    current: &[Member],
    member_key: impl Fn(&Member) -> Key,
) -> MembershipChanges<Member> {
    let MemberBaseline::Delivered(previous_members) = previous else {
        return MembershipChanges {
            appeared: Vec::new(),
            disappeared: Vec::new(),
        };
    };
    MembershipChanges {
        appeared: missing_from(current, previous_members, &member_key),
        disappeared: missing_from(previous_members, current, &member_key),
    }
}

#[cfg(test)]
mod tests {
    use super::{MemberBaseline, MembershipChanges, membership_changes};

    fn changes(
        previous: &MemberBaseline<&'static str>,
        current: &[&'static str],
    ) -> MembershipChanges<&'static str> {
        membership_changes(previous, current, |member| *member)
    }

    #[test]
    fn members_present_at_the_first_delivery_stay_silent() {
        assert_eq!(
            changes(&MemberBaseline::Awaiting, &["phone"]),
            MembershipChanges {
                appeared: Vec::new(),
                disappeared: Vec::new()
            }
        );
    }

    #[test]
    fn a_new_member_appears_once_and_a_gone_member_disappears_once() {
        assert_eq!(
            changes(
                &MemberBaseline::Delivered(vec!["phone", "stick"]),
                &["stick", "headset"]
            ),
            MembershipChanges {
                appeared: vec!["headset"],
                disappeared: vec!["phone"]
            }
        );
    }

    #[test]
    fn an_unchanged_set_stays_silent() {
        assert_eq!(
            changes(&MemberBaseline::Delivered(vec!["phone"]), &["phone"]),
            MembershipChanges {
                appeared: Vec::new(),
                disappeared: Vec::new()
            }
        );
    }
}
