use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SecretsConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub openrouter_management_key: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claude_code_oauth: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gh_auth_token: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsplash_access_key: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caldav_password: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tailscale_api_token: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_assistant_token: Option<PathBuf>,
}

impl SecretsConfig {
    #[must_use]
    pub fn configured_path(&self, secret: SecretFile) -> Option<&Path> {
        match secret {
            SecretFile::OpenrouterManagement => self.openrouter_management_key.as_deref(),
            SecretFile::ClaudeCodeOauth => self.claude_code_oauth.as_deref(),
            SecretFile::GhAuthToken => self.gh_auth_token.as_deref(),
            SecretFile::UnsplashAccessKey => self.unsplash_access_key.as_deref(),
            SecretFile::CaldavPassword => self.caldav_password.as_deref(),
            SecretFile::TailscaleApiToken => self.tailscale_api_token.as_deref(),
            SecretFile::HomeAssistantToken => self.home_assistant_token.as_deref(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretFile {
    OpenrouterManagement,
    ClaudeCodeOauth,
    GhAuthToken,
    UnsplashAccessKey,
    CaldavPassword,
    TailscaleApiToken,
    HomeAssistantToken,
}

impl SecretFile {
    pub const ALL: [SecretFile; 7] = [
        SecretFile::OpenrouterManagement,
        SecretFile::ClaudeCodeOauth,
        SecretFile::GhAuthToken,
        SecretFile::UnsplashAccessKey,
        SecretFile::CaldavPassword,
        SecretFile::TailscaleApiToken,
        SecretFile::HomeAssistantToken,
    ];

    #[must_use]
    pub fn config_key(self) -> &'static str {
        match self {
            SecretFile::OpenrouterManagement => "openrouter_management_key",
            SecretFile::ClaudeCodeOauth => "claude_code_oauth",
            SecretFile::GhAuthToken => "gh_auth_token",
            SecretFile::UnsplashAccessKey => "unsplash_access_key",
            SecretFile::CaldavPassword => "caldav_password",
            SecretFile::TailscaleApiToken => "tailscale_api_token",
            SecretFile::HomeAssistantToken => "home_assistant_token",
        }
    }

    #[must_use]
    pub fn purpose(self) -> &'static str {
        match self {
            SecretFile::OpenrouterManagement => {
                "OpenRouter management key, plain text; a regular API key cannot call \
                 /analytics/query. Shows OpenRouter spend and ranks tool-capable OpenRouter models \
                 by Intelligence Index, within \
                 panel_menus.services.openrouter_credit.max_input_usd_per_million_tokens and \
                 max_output_usd_per_million_tokens."
            }
            SecretFile::ClaudeCodeOauth => {
                "Claude Code credentials JSON (~/.claude/.credentials.json). Pro or Max shows the \
                 usage windows; Enterprise shows spend from ccusage."
            }
            SecretFile::GhAuthToken => {
                "Bare gho_ GitHub OAuth token for /copilot_internal/user. Shows the Copilot quota."
            }
            SecretFile::UnsplashAccessKey => {
                "Unsplash access key (the app's Client-ID, never the secret key). Fetches \
                 wallpapers."
            }
            SecretFile::CaldavPassword => {
                "CalDAV password, plain text; prefer an app password (Nextcloud: Personal settings \
                 → Security). Shows tasks and upcoming events of panel_menus.agenda.caldav."
            }
            SecretFile::TailscaleApiToken => {
                "Tailscale API access token, plain text. Shows the tailnet policy file in the \
                 Tailscale access hover card."
            }
            SecretFile::HomeAssistantToken => {
                "Home Assistant long-lived access token, plain text (Profile → Security). Shows \
                 the entities labelled panel_menus.home.home_assistant.label in the Home menu."
            }
        }
    }

    #[must_use]
    pub fn stored_in(self, secrets_config: &SecretsConfig, config_home: &Path) -> StoredSecret {
        let Some(configured_path) = secrets_config.configured_path(self) else {
            return StoredSecret::Absent;
        };
        let resolved_path = config_home.join(configured_path);
        if resolved_path.is_file() {
            StoredSecret::Present(resolved_path)
        } else {
            tracing::warn!(
                "secrets.{} points at {}, which is not a readable file",
                self.config_key(),
                resolved_path.display()
            );
            StoredSecret::Absent
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum StoredSecret {
    #[default]
    Absent,
    Present(PathBuf),
}

#[derive(Debug, Clone, Default)]
pub struct SecretPaths {
    pub openrouter_management: StoredSecret,
    pub claude_code_oauth: StoredSecret,
    pub gh_auth_token: StoredSecret,
    pub unsplash_access_key: StoredSecret,
    pub caldav_password: StoredSecret,
    pub tailscale_api_token: StoredSecret,
    pub home_assistant_token: StoredSecret,
}

impl SecretPaths {
    #[must_use]
    pub fn discover(secrets_config: &SecretsConfig, config_home: &Path) -> Self {
        Self {
            openrouter_management: SecretFile::OpenrouterManagement
                .stored_in(secrets_config, config_home),
            claude_code_oauth: SecretFile::ClaudeCodeOauth.stored_in(secrets_config, config_home),
            gh_auth_token: SecretFile::GhAuthToken.stored_in(secrets_config, config_home),
            unsplash_access_key: SecretFile::UnsplashAccessKey
                .stored_in(secrets_config, config_home),
            caldav_password: SecretFile::CaldavPassword.stored_in(secrets_config, config_home),
            tailscale_api_token: SecretFile::TailscaleApiToken
                .stored_in(secrets_config, config_home),
            home_assistant_token: SecretFile::HomeAssistantToken
                .stored_in(secrets_config, config_home),
        }
    }

    #[must_use]
    pub fn stored(&self, secret: SecretFile) -> &StoredSecret {
        match secret {
            SecretFile::OpenrouterManagement => &self.openrouter_management,
            SecretFile::ClaudeCodeOauth => &self.claude_code_oauth,
            SecretFile::GhAuthToken => &self.gh_auth_token,
            SecretFile::UnsplashAccessKey => &self.unsplash_access_key,
            SecretFile::CaldavPassword => &self.caldav_password,
            SecretFile::TailscaleApiToken => &self.tailscale_api_token,
            SecretFile::HomeAssistantToken => &self.home_assistant_token,
        }
    }
}
