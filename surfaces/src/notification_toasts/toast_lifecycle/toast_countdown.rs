use iced::time::{Duration, Instant};
use sottomano_system_readings::desktop_notifications::notification_data::ExpireTimeout;
use sottomano_toml_config::{notification_toasts::ToastLifetimeConfig, severity::Severity};

#[derive(Debug, Clone, Copy)]
pub enum Countdown {
    Running { deadline: Instant },
    Paused { remaining: Duration },
    Unlimited,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastLifetime {
    Limited(Duration),
    Unlimited,
}

impl Countdown {
    #[must_use]
    pub fn started(remaining: Duration, now: Instant) -> Self {
        Self::Running {
            deadline: now + remaining,
        }
    }

    #[must_use]
    pub fn counting(toast_lifetime: ToastLifetime, now: Instant) -> Self {
        match toast_lifetime {
            ToastLifetime::Limited(remaining) => Self::started(remaining, now),
            ToastLifetime::Unlimited => Self::Unlimited,
        }
    }

    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "a toast paused after its deadline but before the expiry tick has no time left"
    )]
    pub fn paused(self, now: Instant) -> Self {
        match self {
            Self::Running { deadline } => Self::Paused {
                remaining: deadline.saturating_duration_since(now),
            },
            Self::Paused { .. } | Self::Unlimited => self,
        }
    }

    #[must_use]
    pub fn resumed(self, now: Instant) -> Self {
        match self {
            Self::Paused { remaining } => Self::started(remaining, now),
            Self::Running { .. } | Self::Unlimited => self,
        }
    }

    #[must_use]
    pub fn expiry_at(self, now: Instant) -> CountdownExpiry {
        match self {
            Self::Running { deadline } if deadline <= now => CountdownExpiry::Elapsed,
            Self::Running { .. } | Self::Paused { .. } | Self::Unlimited => {
                CountdownExpiry::Pending
            }
        }
    }

    #[must_use]
    pub fn deadline(self) -> Option<Instant> {
        match self {
            Self::Running { deadline } => Some(deadline),
            Self::Paused { .. } | Self::Unlimited => None,
        }
    }
}

#[must_use]
pub fn lifetime(
    expire_timeout: ExpireTimeout,
    severity: Severity,
    config: &ToastLifetimeConfig,
) -> ToastLifetime {
    match expire_timeout {
        ExpireTimeout::Never => ToastLifetime::Unlimited,
        ExpireTimeout::After(requested) => ToastLifetime::Limited(requested),
        ExpireTimeout::ServerDefault => match config.default_timeout_for(severity) {
            Some(default_timeout) => ToastLifetime::Limited(default_timeout),
            None => ToastLifetime::Unlimited,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CountdownExpiry {
    Elapsed,
    Pending,
}
