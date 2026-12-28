use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LoginSessionIndicatorKey {
    Kernel,
    Seat,
    Login,
    Account,
    ServiceManager,
    Compositor,
    DesktopServices,
}

impl Display for LoginSessionIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            LoginSessionIndicatorKey::Kernel => "Kernel",
            LoginSessionIndicatorKey::Seat => "Seat",
            LoginSessionIndicatorKey::Login => "Login",
            LoginSessionIndicatorKey::Account => "Account",
            LoginSessionIndicatorKey::ServiceManager => "Service manager",
            LoginSessionIndicatorKey::Compositor => "Compositor",
            LoginSessionIndicatorKey::DesktopServices => "Desktop services",
        })
    }
}
