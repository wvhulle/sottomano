use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, clipboard_indicators::ClipboardIndicatorKey,
        idle_pause_indicators::IdlePauseIndicatorKey,
        login_session_indicators::LoginSessionIndicatorKey, tray_indicators::TrayItemKey,
    },
    menu_handles::menu_group_keys::SessionGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SessionIndicatorPath {
    Clipboard(ClipboardIndicatorKey),
    IdlePause(IdlePauseIndicatorKey),
    LoginSession(LoginSessionIndicatorKey),
    Tray(TrayItemKey),
}

impl From<&SessionIndicatorPath> for SessionGroupKey {
    fn from(path: &SessionIndicatorPath) -> Self {
        match path {
            SessionIndicatorPath::Clipboard(_) => SessionGroupKey::Clipboard,
            SessionIndicatorPath::IdlePause(_) => SessionGroupKey::IdlePause,
            SessionIndicatorPath::LoginSession(_) => SessionGroupKey::LoginSession,
            SessionIndicatorPath::Tray(_) => SessionGroupKey::Tray,
        }
    }
}

impl<'path> From<&'path SessionIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path SessionIndicatorPath) -> Self {
        match path {
            SessionIndicatorPath::Clipboard(child) => child,
            SessionIndicatorPath::IdlePause(child) => child,
            SessionIndicatorPath::LoginSession(child) => child,
            SessionIndicatorPath::Tray(child) => child,
        }
    }
}

impl From<PlacedChild<SessionGroupKey, ClipboardIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SessionGroupKey, ClipboardIndicatorKey>) -> Self {
        IndicatorPath::Session(SessionIndicatorPath::Clipboard(placed.child))
    }
}

impl From<PlacedChild<SessionGroupKey, IdlePauseIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SessionGroupKey, IdlePauseIndicatorKey>) -> Self {
        IndicatorPath::Session(SessionIndicatorPath::IdlePause(placed.child))
    }
}

impl From<PlacedChild<SessionGroupKey, LoginSessionIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SessionGroupKey, LoginSessionIndicatorKey>) -> Self {
        IndicatorPath::Session(SessionIndicatorPath::LoginSession(placed.child))
    }
}

impl From<PlacedChild<SessionGroupKey, TrayItemKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SessionGroupKey, TrayItemKey>) -> Self {
        IndicatorPath::Session(SessionIndicatorPath::Tray(placed.child))
    }
}
