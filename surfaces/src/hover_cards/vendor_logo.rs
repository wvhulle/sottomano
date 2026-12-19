use sottomano_system_readings::{
    cpu_memory_compute::pci_gpu_samples::GpuVendor,
    host_machine_identity::udev_hardware_identity::{BusId, CpuVendor},
};

use crate::{
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::value_cells::{LabeledValue, ValueCell},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VendorBrand {
    Logo(SimpleIcon),
    Unbranded,
}

impl VendorBrand {
    #[must_use]
    pub fn glyph_or(self, unbranded_glyph: IconGlyph) -> IconGlyph {
        match self {
            VendorBrand::Logo(logo) => IconGlyph::from(logo),
            VendorBrand::Unbranded => unbranded_glyph,
        }
    }
}

pub trait VendorLogo {
    fn vendor_logo(&self) -> VendorBrand;
}

impl VendorLogo for CpuVendor {
    fn vendor_logo(&self) -> VendorBrand {
        match self {
            CpuVendor::Amd => VendorBrand::Logo(SimpleIcon::AMD),
            CpuVendor::Intel => VendorBrand::Logo(SimpleIcon::Intel),
            CpuVendor::Arm => VendorBrand::Logo(SimpleIcon::Arm),
            CpuVendor::Apple => VendorBrand::Logo(SimpleIcon::Apple),
            CpuVendor::Qualcomm => VendorBrand::Logo(SimpleIcon::Qualcomm),
            CpuVendor::HiSilicon => VendorBrand::Logo(SimpleIcon::Huawei),
            CpuVendor::Unrecognised => VendorBrand::Unbranded,
        }
    }
}

impl VendorLogo for GpuVendor {
    fn vendor_logo(&self) -> VendorBrand {
        VendorBrand::Logo(match self {
            GpuVendor::Nvidia => SimpleIcon::NVIDIA,
            GpuVendor::Intel => SimpleIcon::Intel,
            GpuVendor::Amd => SimpleIcon::AMD,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PciVendorId {
    pub vendor_code: u16,
}

impl VendorLogo for PciVendorId {
    fn vendor_logo(&self) -> VendorBrand {
        match self.vendor_code {
            0x8086 => VendorBrand::Logo(SimpleIcon::Intel),
            0x1002 | 0x1022 => VendorBrand::Logo(SimpleIcon::AMD),
            0x10de => VendorBrand::Logo(SimpleIcon::NVIDIA),
            0x106b => VendorBrand::Logo(SimpleIcon::Apple),
            0x144d => VendorBrand::Logo(SimpleIcon::Samsung),
            0x1462 => VendorBrand::Logo(SimpleIcon::MSI),
            0x1043 => VendorBrand::Logo(SimpleIcon::ASUS),
            0x17aa => VendorBrand::Logo(SimpleIcon::Lenovo),
            0x1028 => VendorBrand::Logo(SimpleIcon::Dell),
            0x103c => VendorBrand::Logo(SimpleIcon::HP),
            0x1025 => VendorBrand::Logo(SimpleIcon::Acer),
            0xf111 => VendorBrand::Logo(SimpleIcon::Framework),
            0x1a58 => VendorBrand::Logo(SimpleIcon::Razer),
            0x2646 => VendorBrand::Logo(SimpleIcon::KingstonTechnology),
            0x1bb1 => VendorBrand::Logo(SimpleIcon::Seagate),
            0x1179 => VendorBrand::Logo(SimpleIcon::Toshiba),
            0x14c3 => VendorBrand::Logo(SimpleIcon::MediaTek),
            0x17cb | 0x168c => VendorBrand::Logo(SimpleIcon::Qualcomm),
            0x14e4 => VendorBrand::Logo(SimpleIcon::Broadcom),
            _ => VendorBrand::Unbranded,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsbVendorId {
    pub vendor_code: u16,
}

impl VendorLogo for UsbVendorId {
    fn vendor_logo(&self) -> VendorBrand {
        match self.vendor_code {
            0x8087 => VendorBrand::Logo(SimpleIcon::Intel),
            0x05ac => VendorBrand::Logo(SimpleIcon::Apple),
            0x04e8 => VendorBrand::Logo(SimpleIcon::Samsung),
            0x054c => VendorBrand::Logo(SimpleIcon::Sony),
            0x28de => VendorBrand::Logo(SimpleIcon::Valve),
            0x0db0 => VendorBrand::Logo(SimpleIcon::MSI),
            0x0b05 => VendorBrand::Logo(SimpleIcon::ASUS),
            0x17ef => VendorBrand::Logo(SimpleIcon::Lenovo),
            0x413c => VendorBrand::Logo(SimpleIcon::Dell),
            0x03f0 => VendorBrand::Logo(SimpleIcon::HP),
            0x1532 => VendorBrand::Logo(SimpleIcon::Razer),
            0x1b1c => VendorBrand::Logo(SimpleIcon::Corsair),
            0x1038 => VendorBrand::Logo(SimpleIcon::Steelseries),
            0x0951 => VendorBrand::Logo(SimpleIcon::KingstonTechnology),
            0x0e8d => VendorBrand::Logo(SimpleIcon::MediaTek),
            0x05c6 | 0x0cf3 => VendorBrand::Logo(SimpleIcon::Qualcomm),
            0x0a5c => VendorBrand::Logo(SimpleIcon::Broadcom),
            0x2357 => VendorBrand::Logo(SimpleIcon::TPLink),
            _ => VendorBrand::Unbranded,
        }
    }
}

impl VendorLogo for BusId {
    fn vendor_logo(&self) -> VendorBrand {
        match *self {
            BusId::Pci { vendor, .. } => PciVendorId {
                vendor_code: vendor,
            }
            .vendor_logo(),
            BusId::Usb { vendor, .. } => UsbVendorId {
                vendor_code: vendor,
            }
            .vendor_logo(),
        }
    }
}

pub struct DistributionIds<'view> {
    pub distribution_names: &'view [String],
}

impl VendorLogo for DistributionIds<'_> {
    fn vendor_logo(&self) -> VendorBrand {
        self.distribution_names
            .iter()
            .find_map(|distribution_id| distribution_logo(distribution_id))
            .map_or(VendorBrand::Unbranded, VendorBrand::Logo)
    }
}

fn distribution_logo(distribution_id: &str) -> Option<SimpleIcon> {
    match distribution_id {
        "nixos" => Some(SimpleIcon::NixOS),
        "arch" => Some(SimpleIcon::ArchLinux),
        "fedora-asahi-remix" => Some(SimpleIcon::AsahiLinux),
        "fedora" => Some(SimpleIcon::Fedora),
        "ubuntu" => Some(SimpleIcon::Ubuntu),
        "debian" => Some(SimpleIcon::Debian),
        "opensuse" | "opensuse-tumbleweed" | "opensuse-leap" | "suse" => Some(SimpleIcon::openSUSE),
        "gentoo" => Some(SimpleIcon::Gentoo),
        "alpine" => Some(SimpleIcon::AlpineLinux),
        "void" => Some(SimpleIcon::VoidLinux),
        "linuxmint" => Some(SimpleIcon::LinuxMint),
        "pop" => Some(SimpleIcon::PopOS),
        "manjaro" => Some(SimpleIcon::Manjaro),
        "endeavouros" => Some(SimpleIcon::EndeavourOS),
        "elementary" => Some(SimpleIcon::elementary),
        "rocky" => Some(SimpleIcon::RockyLinux),
        "almalinux" => Some(SimpleIcon::AlmaLinux),
        "rhel" => Some(SimpleIcon::RedHat),
        "centos" => Some(SimpleIcon::CentOS),
        "kali" => Some(SimpleIcon::KaliLinux),
        "solus" => Some(SimpleIcon::Solus),
        "cachyos" => Some(SimpleIcon::CachyOS),
        "garuda" => Some(SimpleIcon::GarudaLinux),
        "slackware" => Some(SimpleIcon::Slackware),
        _ => None,
    }
}

pub struct PnpManufacturerName<'view> {
    pub manufacturer_name: &'view str,
}

impl VendorLogo for PnpManufacturerName<'_> {
    fn vendor_logo(&self) -> VendorBrand {
        match self.manufacturer_name {
            "Dell Inc." => VendorBrand::Logo(SimpleIcon::Dell),
            "Samsung Electric Company" | "Samsung Display Corp." => {
                VendorBrand::Logo(SimpleIcon::Samsung)
            }
            "LG Electronics" | "LG Display" => VendorBrand::Logo(SimpleIcon::LG),
            "Sony" => VendorBrand::Logo(SimpleIcon::Sony),
            "Lenovo Group Limited" => VendorBrand::Logo(SimpleIcon::Lenovo),
            "Hewlett Packard" | "HP Inc." => VendorBrand::Logo(SimpleIcon::HP),
            "ASUSTek COMPUTER INC" => VendorBrand::Logo(SimpleIcon::ASUS),
            "Acer Technologies" => VendorBrand::Logo(SimpleIcon::Acer),
            "Microstep" => VendorBrand::Logo(SimpleIcon::MSI),
            "Apple Computer Inc" => VendorBrand::Logo(SimpleIcon::Apple),
            "Razer Taiwan Co. Ltd." => VendorBrand::Logo(SimpleIcon::Razer),
            _ => VendorBrand::Unbranded,
        }
    }
}

impl LabeledValue {
    #[must_use]
    pub fn logo_prefixed(key: &'static str, brand: VendorBrand, text: &str) -> Self {
        match brand {
            VendorBrand::Logo(vendor_logo) => LabeledValue::new(
                key,
                ValueCell::BrandedText {
                    text: text.to_owned(),
                    glyph: IconGlyph::from(vendor_logo),
                },
            ),
            VendorBrand::Unbranded => LabeledValue::new(key, text),
        }
    }
}
