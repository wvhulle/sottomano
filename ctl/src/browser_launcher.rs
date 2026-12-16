#[zbus::proxy(
    interface = "work.sottomano.BrowserLauncher1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserLauncher"
)]
pub trait BrowserLauncher {
    fn open(&self) -> zbus::Result<()>;
}
