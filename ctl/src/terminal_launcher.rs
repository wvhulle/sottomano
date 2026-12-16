#[zbus::proxy(
    interface = "work.sottomano.TerminalLauncher1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/TerminalLauncher"
)]
pub trait TerminalLauncher {
    fn open(&self) -> zbus::Result<()>;
}
