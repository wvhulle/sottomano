use crate::bus_contract::ControlCallRefusal;
#[zbus::proxy(
    interface = "work.sottomano.BrowserLauncher1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/BrowserLauncher"
)]
pub trait BrowserLauncher1 {
    fn open(&self) -> Result<(), ControlCallRefusal>;

    fn open_address(&self, url: &str) -> Result<(), ControlCallRefusal>;

    fn reopen(&self) -> Result<(), ControlCallRefusal>;
}
