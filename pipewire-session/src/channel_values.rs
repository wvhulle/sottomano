#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MuteState {
    #[default]
    Audible,
    Muted,
}

impl MuteState {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            MuteState::Audible => MuteState::Muted,
            MuteState::Muted => MuteState::Audible,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            MuteState::Audible => "active",
            MuteState::Muted => "muted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLevels {
    pub percent: i64,
    pub mute_state: MuteState,
    pub device: DeviceDescription,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceDescription {
    Described(String),
    Undescribed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum DefaultChannel {
    Resolved(ChannelLevels),
    #[default]
    Listing,
    NoDevice,
    Unchosen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnchosenDefaults {
    Neither,
    Output,
    Input,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAudio {
    Silent,
    Audible,
    Muted,
}
