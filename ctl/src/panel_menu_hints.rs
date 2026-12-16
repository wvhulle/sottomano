#[zbus::proxy(
    interface = "work.sottomano.PanelMenuHints1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/PanelMenuHints"
)]
pub trait PanelMenuHints {
    fn show(&self) -> zbus::Result<()>;

    fn hide(&self) -> zbus::Result<()>;
}
