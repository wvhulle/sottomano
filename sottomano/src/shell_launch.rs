use std::{path::PathBuf, sync::Arc};

use iced::Font;
use iced_exwlshell::{build_pattern::daemon, settings::ExWlSettings};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_compositors::compositor_connection::CompositorBackendConsumer;
use sottomano_toml_config::{Config, ConfigFile, LoadError, SecretPaths};

use crate::{
    compact_tokio_executor::CompactTokioExecutor,
    desktop_shell::{DesktopShell, WaylandLink},
    message_subscriptions,
};

pub(crate) struct DesktopShellLaunch {
    pub(crate) wayland: WaylandLink,
    pub(crate) wl_settings: ExWlSettings,
    pub(crate) config: Config,
    pub(crate) config_file: ConfigFile,
    pub(crate) secrets: SecretPaths,
    pub(crate) config_home: PathBuf,
    pub(crate) loaded: Result<Box<Config>, Arc<LoadError>>,
    pub(crate) default_font: Font,
    pub(crate) font_data: Vec<u8>,
}

impl CompositorBackendConsumer for DesktopShellLaunch {
    type Outcome = Result<(), iced_exwlshell::Error>;

    fn consume_backend<Backend: CompositorBackend>(self, backend: Backend) -> Self::Outcome {
        let Self {
            wayland,
            wl_settings,
            config,
            config_file,
            secrets,
            config_home,
            loaded,
            default_font,
            font_data,
        } = self;
        daemon(
            move || {
                DesktopShell::new(
                    wayland.clone(),
                    config.clone(),
                    config_file.clone(),
                    secrets.clone(),
                    config_home.clone(),
                    backend.clone(),
                    loaded.clone(),
                )
            },
            DesktopShell::<Backend>::namespace,
            DesktopShell::<Backend>::update,
            DesktopShell::<Backend>::view,
        )
        .style(|_shell: &DesktopShell<Backend>, theme| DesktopShell::<Backend>::style(theme))
        .theme(DesktopShell::<Backend>::theme)
        .subscription(message_subscriptions::subscription::<Backend>)
        .executor::<CompactTokioExecutor>()
        .wl_settings(wl_settings)
        .default_font(default_font)
        .antialiasing(true)
        .font(font_data)
        .run()
    }
}
