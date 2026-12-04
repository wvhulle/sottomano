use sottomano_surfaces::indicator_group_identity::IndicatorGroupTitle;
use sottomano_system_readings::network_connectivity::interface_bus_attachment::InterfaceAttachment;

#[derive(Debug, Clone, Copy)]
pub struct AttachmentTitles {
    pub built_in: &'static str,
    pub usb: &'static str,
}

impl AttachmentTitles {
    fn base_title(self, attachment: InterfaceAttachment) -> &'static str {
        match attachment {
            InterfaceAttachment::BuiltIn => self.built_in,
            InterfaceAttachment::Usb => self.usb,
        }
    }

    pub fn group_titles(
        self,
        attachments: impl IntoIterator<Item = InterfaceAttachment>,
    ) -> Vec<IndicatorGroupTitle> {
        IndicatorGroupTitle::numbered_namesakes(
            attachments
                .into_iter()
                .map(|attachment| self.base_title(attachment)),
        )
    }
}
