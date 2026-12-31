use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionMeaning {
    Accept,
    Decline,
    Postpone,
    Cancel,
    Delete,
    Open,
    ShowInFolder,
    Retry,
    Reply,
    Copy,
    MoveWindow,
    Quit,
    MarkRead,
    Dismiss,
    Settings,
    Unrecognised,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ActionMeaningSource {
    #[default]
    Inferred,
    Stated(ActionMeaning),
}
