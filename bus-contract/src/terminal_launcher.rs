use crate::bus_contract::ControlCallRefusal;
#[zbus::proxy(
    interface = "work.sottomano.TerminalLauncher1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/TerminalLauncher"
)]
pub trait TerminalLauncher1 {
    fn open(&self) -> Result<(), ControlCallRefusal>;
}
