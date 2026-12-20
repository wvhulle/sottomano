use crate::bus_contract::ControlCallRefusal;
#[zbus::proxy(
    interface = "work.sottomano.PanelMenuHints1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/PanelMenuHints"
)]
pub trait PanelMenuHints1 {
    fn show(&self) -> Result<(), ControlCallRefusal>;

    fn hide(&self) -> Result<(), ControlCallRefusal>;
}
