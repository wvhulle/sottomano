use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::{
    FilesystemUsage, MountAccess,
};

pub(super) struct MountAccessIndicator<'view> {
    pub usage: &'view FilesystemUsage,
}

fn access_text(access: MountAccess) -> &'static str {
    match access {
        MountAccess::ReadWrite => "read-write",
        MountAccess::ReadOnly => "read-only",
    }
}

impl MountAccessIndicator<'_> {
    pub(super) fn label(&self) -> String {
        access_text(self.usage.access).to_owned()
    }
}

impl From<&MountAccessIndicator<'_>> for Section {
    fn from(mount_access_indicator: &MountAccessIndicator<'_>) -> Self {
        let joined = |parts: Vec<String>| parts.join("  ");
        Section::new(dictionary_table([
            LabeledValue::new(
                "Mounted at",
                joined(
                    mount_access_indicator
                        .usage
                        .mount
                        .mount_points
                        .iter()
                        .map(|mount_point| mount_point.display().to_string())
                        .collect(),
                ),
            ),
            LabeledValue::new("Access", access_text(mount_access_indicator.usage.access)),
            LabeledValue::new(
                "Filesystem",
                mount_access_indicator.usage.mount.fs_type.clone(),
            ),
            LabeledValue::new(
                "Devices",
                joined(
                    mount_access_indicator
                        .usage
                        .mount
                        .devices
                        .iter()
                        .map(|device| device.name.clone())
                        .collect(),
                ),
            ),
        ]))
        .titled("Mounting")
    }
}
