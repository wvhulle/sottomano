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
